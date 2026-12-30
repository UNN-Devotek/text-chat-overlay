"""Compare one system and display session at a time."""
import argparse
import csv
import json
import math
from pathlib import Path
from statistics import mean, median


def percentile(values, fraction):
    return sorted(values)[math.ceil(len(values) * fraction) - 1]


def lines(path):
    if not path.exists():
        return []
    return [json.loads(line) for line in path.read_text(encoding='utf-8-sig').splitlines()]


def frames(path):
    if not path.exists():
        return []
    with path.open(encoding='utf-8-sig', newline='') as stream:
        for row in csv.reader(stream):
            header = [name.strip().lower() for name in row]
            for name in ('msbetweenpresents', 'frametime'):
                if name in header:
                    index = header.index(name)
                    try:
                        values = [float(r[index]) for r in csv.reader(stream) if r]
                    except (ValueError, IndexError):
                        return []
                    if all(math.isfinite(v) and v > 0 for v in values):
                        return values
                    return []
    return []


def aligned(events):
    hosts = [e['time'] for e in events if e['mark'] == 'host']
    pages = [e['time'] for e in events if e['mark'] == 'sync']
    if not pages or len(pages) != len(hosts):
        return []
    offsets = [(page, host - page) for page, host in zip(pages, hosts)]
    result = []
    for event in events:
        if event['mark'] in ('rangeCommit', 'shellCommit', 'inputReady'):
            page = event['time']
            _, offset = min(offsets, key=lambda pair: abs(page - pair[0]))
            event = dict(event, time=page + offset)
        result.append(event)
    return result


def delivery(events):
    received, commits = {}, []
    for event in events:
        if event['mark'] == 'receive':
            seq = event['sequence']
            if seq in received:
                return [], []
            received[seq] = (int(event['last']), event['time'])
        elif event['mark'] == 'rangeCommit':
            commits.append((event['time'], int(event['last'])))
    if len({key for key, _ in received.values()}) != len(received):
        return [], []
    commits.sort()
    steady, burst = [], []
    for seq, (key, time) in received.items():
        if not 121 <= seq <= 280:
            continue
        finish = next((t for t, last in commits if t >= time and last >= key), None)
        if finish is None:
            continue
        if 151 <= seq <= 250:
            burst.append((time, finish))
        else:
            steady.append(finish - time)
    if len(burst) == 100:
        return steady, [max(end for _, end in burst) - min(t for t, _ in burst)]
    return steady, []


def summarize(path, platform, early):
    data = {}

    def put(metric, values, count, aggregate=median):
        valid = [v for v in values if v is not None and math.isfinite(v) and v >= 0]
        data[metric] = (aggregate(valid) if len(valid) == count and count else None, len(valid))

    intervals = frames(path / 'frames.csv')
    if not early:
        expected = len(intervals) if 119000 <= sum(intervals) <= 121000 else -1
        put('frames.median_ms', intervals, expected)
        put('frames.p99_ms', intervals, expected, lambda v: percentile(v, .99))
        put('frames.low_fps', intervals, expected,
            lambda v: 1000 / mean(sorted(v, reverse=True)[:math.ceil(len(v) / 100)]))
    if path.name == 'game':
        return data
    created = None
    for phase in (['idle', 'hidden'] if early else ['idle', 'hidden', 'game', 'busy']):
        samples = lines(path / (phase + '.jsonl'))
        if samples and phase == 'idle':
            created = samples[0]['created']
        if any(s.get('shared') or created is None or abs(s['created'] - created) > 1 for s in samples):
            samples = []
        samples = samples[1:]
        count = 60 if phase == 'busy' else 120
        for field in (['private', 'working'] if platform == 'windows' else ['private', 'pss', 'rss', 'swap', 'swap_pss']):
            values = [s[field] / 2**20 for s in samples if s.get(field) is not None]
            put(f'{phase}.{field}_median_MiB', values, count)
            put(f'{phase}.{field}_peak_MiB', values, count, max)
        if phase != 'game':
            cpu = [s.get('cpu') for s in samples]
            put(phase + '.mean_cpu', cpu, count, mean)
            put(phase + '.p95_cpu', cpu, count, lambda v: percentile(v, .95))
    visible = lines(path / 'visible.jsonl')
    put('visible_ms', [e['time'] - created for e in visible
                       if created is not None and e['mark'] == 'visible'], 1)
    if not early and path.name == 'tauri':
        events = aligned(lines(path / 'performance.jsonl'))
        wall = [e['unix'] - e['time'] for e in events if e['mark'] == 'wall']
        for mark in ('shellCommit', 'inputReady'):
            times = [e['time'] + wall[0] - created for e in events
                     if e['mark'] == mark and len(wall) == 1 and created is not None]
            put(mark + '_ms', times[:1], 1)
        sequences = [event['sequence'] for event in events if event['mark'] == 'receive']
        complete = sorted(sequences) == list(range(1, 281))
        data['received'] = (len(sequences) if complete else None, len(sequences))
        steady, drain = delivery(events)
        put('steady.p95_ms', steady, 60, lambda v: percentile(v, .95))
        put('burst.ms', drain, 1)
    return data


LIMITS = {'idle.mean_cpu': 10, 'idle.p95_cpu': 20, 'hidden.mean_cpu': 3,
          'hidden.p95_cpu': 10, 'steady.p95_ms': 250, 'burst.ms': 2000}
RISE = {'frames.median_ms': 2, 'frames.p99_ms': 5}


def compare(name, pairs, early=False):
    if any(x is None for pair in pairs for x in pair):
        return 'MISSING'
    cpu = name.endswith('.mean_cpu')
    target = name == 'visible_ms' or (
        not name.startswith('game.') and (cpu or name.endswith('.private_median_MiB')))
    if any(t > LIMITS.get(name, math.inf) for e, t, *_ in pairs):
        return 'FAIL limit'
    if name in RISE and any(100 * (t / g - 1) > RISE[name] + 1e-9 for e, t, g in pairs):
        return 'FAIL game'
    if cpu and not early and all(max(e, t) < .5 for e, t, *_ in pairs):
        return 'PASS CPU exception'
    signs = {(t > e) - (t < e) for e, t, *_ in pairs}
    better = 1 if name.endswith('_fps') else -1
    if signs == {-better}:
        return 'FAIL regression' if target or name in LIMITS or name in RISE else 'regression'
    if len(signs) > 1:
        return 'INCONCLUSIVE'
    if target:
        if signs != {better} or median((e - t) / e for e, t in pairs) < .30 - 1e-12:
            return 'FAIL target'
        return 'PASS'
    return 'gain' if signs == {better} else 'tie'


def fmt(value):
    return 'missing' if value is None else f'{value:.4f}'


def change(base, value):
    return 100 * (value - base) / base if base and value is not None else None


def report(root, platform, early):
    arms = ['electron', 'tauri', 'game']
    blocks = [[summarize(root / str(i) / arm, platform, early) for arm in arms]
              for i in range(1, 2 if early else 4)]
    status = []
    for name in blocks[0][0]:
        pairs, deltas, gains = [], [], []
        game = name.startswith('frames.')
        for index, block in enumerate(blocks, 1):
            entries = [arm[name] for arm in block[:3 if game else 2]]
            pair = [value for value, count in entries]
            pairs.append(pair)
            e, t = pair[:2]
            delta = t - e if None not in (e, t) else None
            deltas.append(delta)
            gains.append(change(e, t))
            print(name, index, *(f'{arm}={fmt(v)}(n={n})' for arm, (v, n) in zip(arms, entries)),
                  'delta=' + fmt(delta), 'change%=' + fmt(gains[-1]))
        result = compare(name, pairs, early)
        status.append(result)
        for label, values in [('delta', deltas), ('change%', gains)]:
            print('median', label, fmt(median(values) if None not in values else None))
        if game:
            for i in range(2):
                changes = [change(pair[2], pair[i]) for pair in pairs]
                print(arms[i], 'vs game %', *map(fmt, changes), 'median',
                      fmt(median(changes) if None not in changes else None))
        print(name, result)
    if not early:
        for name in ('shellCommit_ms', 'inputReady_ms', 'received', 'steady.p95_ms', 'burst.ms'):
            entries = [block[1][name] for block in blocks]
            if name in ('shellCommit_ms', 'inputReady_ms'):
                result = 'info'
            elif any(v is None for v, _ in entries):
                result = 'MISSING'
            elif any(v > LIMITS.get(name, math.inf) for v, _ in entries):
                result = 'FAIL limit'
            else:
                result = 'PASS'
            print(name, result, 'Tauri only', *(f'{fmt(v)}(n={n})' for v, n in entries))
            status.append(result)
        inventories = [inventory(root / (arm + '.json')) for arm in arms[:2]]
        for kind in (['setup', 'portable'] if platform == 'windows' else ['appimage', 'deb']):
            sizes = [inv.get(kind, {}).get('bytes') for inv in inventories]
            result = 'MISSING' if not all(sizes) else 'PASS' if sizes[1] <= sizes[0] else 'FAIL'
            print(kind, 'bytes', *[f'{fmt(v)}(n={int(bool(v))})' for v in sizes],
                  'change%=' + fmt(change(*sizes)), result)
            status.append(result)
        for arm in arms[:2]:
            samples = lines(root / arm / 'growth.jsonl')
            growth = None
            if len(samples) == 901 and all(
                s.get('private') is not None and not s.get('shared')
                and s.get('created') == samples[0].get('created') for s in samples
            ):
                growth = samples[900]['private'] - samples[180]['private']
            result = 'MISSING' if growth is None else 'investigate' if growth >= 50000000 else 'ok'
            print(arm, 'growth bytes', fmt(growth), 'n=', len(samples), result)
            status.append(result)
    return any(s.startswith(('MISSING', 'FAIL', 'INCONCLUSIVE', 'investigate')) for s in status)


def inventory(path):
    return json.loads(path.read_text(encoding='utf-8-sig')) if path.exists() else {}


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('root', type=Path)
    parser.add_argument('platform', choices=['linux', 'windows'])
    parser.add_argument('--early', action='store_true')
    args = parser.parse_args()
    raise SystemExit(int(report(args.root, args.platform, args.early)))
