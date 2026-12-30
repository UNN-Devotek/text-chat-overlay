"""Attach to one overlay PID. Emit JSON lines at one-second intervals."""
import argparse
import json
import os
import sys
import time
from pathlib import Path


def stat(line):
    fields = line[line.rindex(')') + 2:].split()
    return int(fields[1]), int(fields[19]), sum(map(int, fields[11:15]))


def rollup(lines):
    fields = {k: int(v.split()[0]) * 1024 for k, v in
              (line.split(':', 1) for line in lines if ':' in line)}
    return dict(private=fields['Private_Clean'] + fields['Private_Dirty'] + fields['Swap'],
                swap=fields['Swap'], swap_pss=fields['SwapPss'],
                pss=fields['Pss'] + fields['SwapPss'], rss=fields['Rss'])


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

    def read(self, pid, memory, earliest):
        path = Path('/proc') / str(pid)
        parent, start, cpu = stat((path / 'stat').read_text(errors='replace'))
        try:
            memory = rollup((path / 'smaps_rollup').read_text().splitlines()) if memory else {}
        except (OSError, KeyError):
            line = (path / 'stat').read_text(errors='replace')
            if line[line.rindex(')') + 2] == 'Z':
                memory = {}
            else:
                raise
        if stat((path / 'stat').read_text(errors='replace'))[1] != start:
            raise ProcessLookupError
        return parent, start, (self.boot + start / self.tick) * 1000, cpu / self.tick, memory


class Tree:
    def __init__(self, root, system=None):
        if system:
            self.system = system
        elif os.name == 'nt':
            from windows import Windows
            self.system = Windows()
        else:
            self.system = Linux()
        self.root = root
        self.live = {}
        self.previous = None
        self.created = None

    def scan(self, memory, retry=True):
        parents = self.system.parents()
        children = {}
        for pid, parent in parents.items():
            children.setdefault(parent, []).append(pid)
        pending = [(pid, 0) for pid in self.live if pid != self.root and pid in parents]
        pending.append((self.root, 0))
        live, totals, missing = {}, {}, set()
        total = 0
        created = None
        while pending:
            pid, earliest = pending.pop()
            if pid in live or pid in missing:
                continue
            try:
                parent, start, wall, cpu, counters = self.system.read(pid, memory, earliest)
            except (ProcessLookupError, FileNotFoundError):
                # A Linux parent may have waited for this child since we read its ticks.
                if retry and isinstance(self.system, Linux):
                    return self.scan(memory, False)
                continue
            except (OSError, ValueError, KeyError, IndexError):
                if pid in self.system.parents():
                    missing.add(pid)
                continue
            if start < earliest or parent != parents.get(pid):
                continue
            old = self.live.get(pid)
            if old and old[0] != start:
                if pid == self.root:
                    raise SystemExit('Root PID reused')
                if not earliest:
                    continue

            if pid == self.root:
                created = wall
            live[pid] = start, cpu
            total += cpu
            for key, value in counters.items():
                totals[key] = totals.get(key, 0) + value
            pending.extend((child, start) for child in children.get(pid, []))
        if created is None:
            if self.root not in missing or self.created is None:
                raise SystemExit('Root unavailable')
            created = self.created
            live[self.root] = self.live[self.root]
        self.created = created
        if hasattr(self.system, 'retire'):
            total += self.system.retire(live)
        self.live = live
        return created, live, missing, total, totals

    def sample(self):
        now = time.monotonic()
        created, live, missing, total, totals = self.scan(True)
        usage = None
        if self.previous and not missing:
            then, baseline = self.previous
            usage = 100 * (total - baseline) / (now - then)
        self.previous = None if missing else (now, total)
        return dict(created=created, time=time.time() * 1000, processes=live,
                    missing=sorted(missing), cpu=usage, **({} if missing else totals))


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('pid', type=int)
    parser.add_argument('--shared', action='store_true', help='Flag unattributable helpers')
    parser.add_argument('phase', choices=['idle', 'hidden', 'busy', 'growth', 'game'])
    parser.add_argument('--output', type=Path)
    args = parser.parse_args()
    output = args.output.open('w', encoding='utf-8') if args.output else sys.stdout
    tree = Tree(args.pid)
    start = time.monotonic()
    for second in range({'busy': 60, 'growth': 900}.get(args.phase, 120) + 1):
        deadline = start + second
        while os.name == 'nt' and time.monotonic() + .01 < deadline:
            time.sleep(.01)
            tree.scan(False)
        time.sleep(max(0, deadline - time.monotonic()))
        sample = tree.sample()
        sample['shared'] = args.shared
        print(json.dumps(sample), file=output, flush=True)
