"""Attach to one overlay PID. Emit JSON lines at one-second intervals."""
import argparse
import json
import os
import time
from pathlib import Path


def stat(line):
    fields = line[line.rindex(')') + 2:].split()
    return int(fields[1]), int(fields[19]), int(fields[11]) + int(fields[12])


def rollup(lines):
    fields = {k: int(v.split()[0]) * 1024 for k, v in
              (line.split(':', 1) for line in lines if ':' in line)}
    return dict(private=fields['Private_Clean'] + fields['Private_Dirty'],
                pss=fields['Pss'], rss=fields['Rss'])


class Linux:
    def __init__(self):
        self.tick = os.sysconf('SC_CLK_TCK')
        self.boot = time.time() - time.clock_gettime(time.CLOCK_BOOTTIME)

    def parents(self):
        result = {}
        for path in Path('/proc').iterdir():
            if path.name.isdecimal():
                try:
                    result[int(path.name)] = stat((path / 'stat').read_text(errors='replace'))[0]
                except (OSError, ValueError, IndexError):
                    continue
        return result

    def read(self, pid):
        path = Path('/proc') / str(pid)
        parent, start, cpu = stat((path / 'stat').read_text(errors='replace'))
        memory = rollup((path / 'smaps_rollup').read_text().splitlines())
        if stat((path / 'stat').read_text(errors='replace'))[1] != start:
            raise ValueError('PID reused')
        return parent, start, (self.boot + start / self.tick) * 1000, cpu / self.tick, memory


class Tree:
    def __init__(self, root):
        if os.name == 'nt':
            from windows import Windows
            self.system = Windows()
        else:
            self.system = Linux()
        self.root = root
        self.live = {}
        self.previous = None

    def sample(self):
        now = time.monotonic()
        parents = self.system.parents()
        children = {}
        for pid, parent in parents.items():
            children.setdefault(parent, []).append(pid)
        pending = [(self.root, 0)]
        pending.extend((pid, 0) for pid in self.live if pid != self.root and pid in parents)
        live, totals, missing = {}, {}, set()
        delta = 0
        created = None
        while pending:
            pid, earliest = pending.pop()
            if pid in live or pid in missing:
                continue
            try:
                parent, start, wall, cpu, memory = self.system.read(pid)
            except (OSError, ValueError, KeyError, IndexError):
                missing.add(pid)
                continue
            if start < earliest or parent != parents.get(pid):
                missing.add(pid)
                continue
            old = self.live.get(pid)
            if old and old[0] != start:
                if pid == self.root:
                    raise SystemExit('Root PID reused')
                if not earliest:
                    continue
                old = None
            if pid == self.root:
                created = wall
            live[pid] = start, cpu
            delta += cpu - (old[1] if old else 0)
            for key, value in memory.items():
                totals[key] = totals.get(key, 0) + value
            pending.extend((child, start) for child in children.get(pid, []))
        if created is None:
            raise SystemExit('Root unavailable')
        complete = self.previous is not None and not missing and all(
            pid in live and live[pid][0] == previous[0] for pid, previous in self.live.items()
        )
        usage = 100 * delta / (now - self.previous) if complete else None
        self.previous = now if not missing else None
        self.live = live
        return dict(created=created, time=time.time() * 1000, processes=live,
                    missing=sorted(missing), cpu=usage, **({} if missing else totals))


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('pid', type=int)
    parser.add_argument('--shared', action='store_true', help='Flag unattributable helpers')
    parser.add_argument('phase', choices=['idle', 'hidden', 'busy', 'growth', 'game'])
    args = parser.parse_args()
    tree = Tree(args.pid)
    start = time.monotonic()
    for second in range({'busy': 60, 'growth': 900}.get(args.phase, 120) + 1):
        time.sleep(max(0, start + second - time.monotonic()))
        sample = tree.sample()
        sample['shared'] = args.shared
        print(json.dumps(sample), flush=True)
