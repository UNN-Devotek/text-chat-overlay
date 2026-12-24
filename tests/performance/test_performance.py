import contextlib
import io
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

SCRIPTS = Path(__file__).resolve().parents[2] / 'experiments/performance'
sys.path.insert(0, str(SCRIPTS))
from report import compare, delivery, frames, report
from sample import Tree, rollup, stat


class Performance(unittest.TestCase):
    def test_proc(self):
        self.assertEqual(stat('4 (a ) b) S 3 ' + '0 ' * 9 + '12 13 4 5 ' + '0 ' * 4 + '91'), (3, 91, 34))
        self.assertEqual(rollup(['Private_Clean: 1 kB', 'Private_Dirty: 2 kB',
                                 'Swap: 4 kB', 'SwapPss: 3 kB', 'Pss: 5 kB', 'Rss: 9 kB']),
                         dict(private=7168, swap=4096, swap_pss=3072, pss=8192, rss=9216))

    def test_tree(self):
        tree = Tree(os.getpid())
        with subprocess.Popen([sys.executable, '-c', 'import time; time.sleep(10)']) as child:
            try:
                first = tree.sample()
                second = tree.sample()
                self.assertIn(child.pid, first['processes'])
                self.assertGreater(second['private'], 0)
                self.assertEqual(first['created'], second['created'])
                self.assertGreaterEqual(second['cpu'], 0)
            finally:
                child.terminate()
                child.wait(timeout=3)

    @patch('sample.time.monotonic', side_effect=range(20))
    def test_lifetimes(self, _):
        class System:
            rows = {1: (0, 10, 1), 2: (1, 11, 2), 3: (1, 9, 8)}

            def parents(self):
                return {pid: row[0] for pid, row in self.rows.items()}

            def read(self, pid, memory, earliest):
                parent, start, cpu = self.rows[pid]
                if cpu is None:
                    raise PermissionError
                if cpu == -1:
                    raise ProcessLookupError
                return parent, start, start, cpu, dict(private=10)

        system = System()
        tree = Tree(1, system)
        self.assertEqual(tree.sample()['private'], 20)
        system.rows.update({1: (0, 10, 4), 2: (1, 11, -1)})
        self.assertEqual(tree.sample()['cpu'], 100)
        system.rows[2] = (1, 12, 1)
        self.assertEqual(tree.sample()['cpu'], 100)
        system.rows[2] = (8, 13, 7)
        self.assertEqual(tree.sample()['private'], 10)
        system.rows[2] = (1, 14, None)
        sample = tree.sample()
        self.assertEqual(sample['missing'], [2])
        self.assertIsNone(sample['cpu'])
        self.assertNotIn('private', sample)
        system.rows[1] = (0, 15, 0)
        with self.assertRaises(SystemExit):
            tree.sample()

    def test_windows_retirement(self):
        with patch('ctypes.WinDLL', create=True):
            import windows
        system = windows.Windows()
        system.handles = {1: 8, 2: 9}
        with patch.object(windows, 'times', return_value=(20, 30, 2.5)), \
                patch.object(windows.kernel, 'CloseHandle') as close:
            self.assertEqual(system.retire({1: (10, 1)}), 2.5)
            self.assertEqual(system.retire({1: (10, 1)}), 2.5)
            close.assert_called_once_with(9)
            with self.assertRaises(ProcessLookupError):
                system.read(1, True, 21)
            self.assertEqual(system.finished, 2.5)

    def test_targets(self):
        self.assertEqual(compare('visible_ms', [(100, 70)] * 3), 'PASS')
        self.assertEqual(compare('visible_ms', [(100, 71)] * 3), 'FAIL target')
        self.assertEqual(compare('idle.mean_cpu', [(.1, .2)] * 3), 'PASS CPU exception')
        self.assertEqual(compare('hidden.mean_cpu', [(6, 4)] * 3), 'FAIL limit')
        self.assertEqual(compare('frames.p99_ms', [(12, 11, 10)] * 3), 'FAIL game')
        self.assertEqual(compare('visible_ms', [(10, 4), (5, 7), (5, 4)]), 'INCONCLUSIVE')
        self.assertEqual(compare('busy.mean_cpu', [(None, .1)] * 3), 'MISSING')

        for name, limit in [('idle.mean_cpu', 10), ('idle.p95_cpu', 20),
                            ('hidden.mean_cpu', 3), ('hidden.p95_cpu', 10)]:
            self.assertEqual(compare(name, [(50, limit + .01)] * 3), 'FAIL limit')
            self.assertFalse(compare(name, [(50, limit)] * 3).startswith('FAIL'))
        for name, limit in [('frames.median_ms', 102), ('frames.p99_ms', 105)]:
            self.assertEqual(compare(name, [(110, limit + .01, 100)] * 3), 'FAIL game')
            self.assertEqual(compare(name, [(110, limit, 100)] * 3), 'gain')
        self.assertEqual(compare('frames.low_fps', [(10, 9)] * 3), 'regression')
        self.assertEqual(compare('idle.private_median_MiB', [(10, 8)] * 3), 'FAIL target')
        self.assertEqual(compare('busy.mean_cpu', [(.4, .5)] * 3), 'FAIL regression')
        self.assertEqual(compare('visible_ms', [(10, 9), (10, 7), (10, 5)]), 'PASS')

    def test_export(self):
        result = subprocess.run(['node', SCRIPTS / 'load.mjs', 'busy', 'export'],
                                capture_output=True, text=True, timeout=5, check=True)
        rows = [json.loads(line) for line in result.stdout.splitlines()]
        self.assertEqual(len(rows), 160)
        self.assertEqual(sum(row['second'] == 30 for row in rows), 100)
        for index, row in enumerate(rows, 121):
            self.assertEqual(row['sender'], (index - 1) % 20)
            self.assertEqual(row['message'], f'TCO-{index:06d}'.ljust(64, 'x'))

    def test_delivery(self):
        events = []
        for seq in range(121, 281):
            events.append(dict(mark='receive', sequence=seq, last=str(seq), time=seq))
            if not 151 <= seq < 250:
                events.append(dict(mark='rangeCommit', last=str(seq), time=seq + 5))
        self.assertEqual(delivery(events), ([5] * 60, [104]))
        self.assertEqual(delivery(events + [events[0]]), ([], []))

        events = [dict(mark='receive', sequence=i, last=str(i + 800), time=i)
                  for i in range(150, 252)]
        events += [dict(mark='rangeCommit', last='1051', time=t) for t in (149, 3000, 4000)]
        self.assertEqual(delivery(events), ([2850, 2749], [2849]))

    def test_session(self):
        def write(path, rows):
            path.write_text(''.join(json.dumps(row) + '\n' for row in rows))

        def run():
            with contextlib.redirect_stdout(io.StringIO()) as output:
                failed = report(root, 'linux', False)
            return failed, output.getvalue()

        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            for arm, cost in [('electron', 10), ('tauri', 7), ('game', 8)]:
                if arm != 'game':
                    inventory = {kind: dict(bytes=cost) for kind in ('deb', 'appimage')}
                    (root / (arm + '.json')).write_text(json.dumps(inventory))
                    (root / arm).mkdir()
                    write(root / arm / 'growth.jsonl', [dict(private=1, created=1)] * 901)
                for block in '123':
                    path = root / block / arm
                    path.mkdir(parents=True)
                    frames_csv = path / 'frames.csv'
                    # The slowest 1% has two different intervals.
                    frames_csv.write_text('frametime\n' + (f'{cost}\n' * 196 + f'{cost * 2}\n' * 2
                                           + f'{cost * 3}\n{cost * 5}\n') * round(120000 / (208 * cost)))
                    if arm == 'game':
                        continue
                    write(path / 'visible.jsonl', [dict(mark='visible', time=100 + cost)])
                    for phase in ['idle', 'hidden', 'busy', 'game']:
                        sample = dict(created=100, cpu=cost / 5, private=cost * 2**20,
                                      pss=2, rss=3, swap=0, swap_pss=0)
                        count = 60 if phase == 'busy' else 120
                        peak = dict(sample, cpu=cost / 2, private=cost * 2**21)
                        write(path / (phase + '.jsonl'), [sample] * (count + 1 - count // 10)
                              + [peak] * (count // 10))
                    if arm == 'electron':
                        continue
                    events = [dict(mark='wall', unix=100, time=0), dict(mark='host', time=10),
                              dict(mark='sync', time=110), dict(mark='shellCommit', time=103),
                              dict(mark='inputReady', time=108)]
                    for seq in range(1, 281):
                        events.extend([dict(mark='receive', last=str(seq), sequence=seq, time=seq * 10),
                                       dict(mark='rangeCommit', last=str(seq), time=seq * 10 + (115 if seq in (121, 122, 123, 124) else 105))])
                    write(path / 'performance.jsonl', events)
            failed, output = run()
            self.assertFalse(failed, output)
            for expected in ['visible_ms PASS', 'inputReady_ms info Tauri only 8.0000',
                             'steady.p95_ms PASS Tauri only 15.0000', 'burst.ms PASS Tauri only 995.0000',
                             'frames.low_fps gain', 'tauri=35.7143', 'frames.p99_ms 1 electron=20.0000',
                             'idle.mean_cpu 1 electron=2.3000', 'idle.p95_cpu 1 electron=5.0000',
                             'idle.private_peak_MiB 1 electron=20.0000', 'median delta -3.0000',
                             'median change% -30.0000', 'tauri vs game % -12.5000', 'electron vs game % 25.0000',
                             'idle.mean_cpu PASS', 'idle.private_median_MiB PASS']:
                self.assertIn(expected, output)
            self.assertIn('electron vs game % 25.0000', output.split('frames.median_ms gain')[0])
            for event in events:
                if event['mark'] == 'rangeCommit':
                    event['time'] += 3000
            write(root / '1/tauri/performance.jsonl', events)
            (root / 'tauri.json').write_text('{"deb":{"bytes":11},"appimage":{"bytes":10}}')
            write(root / 'tauri/growth.jsonl', [dict(private=0)] * 900 + [dict(private=50000000)])
            failed, output = run()
            self.assertTrue(failed)
            for expected in ['burst.ms FAIL limit', 'steady.p95_ms FAIL limit',
                             'change%=10.0000 FAIL', 'change%=0.0000 PASS', 'investigate']:
                self.assertIn(expected, output)

    def test_incomplete_session(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            path = root / '1' / 'tauri'
            path.mkdir(parents=True)
            (path / 'frames.csv').write_text('hardware\nfps,frametime\n90,11\n100,10\n')
            self.assertEqual(frames(path / 'frames.csv'), [11, 10])
            for cell in ['bad', 'nan', '', 'inf']:
                (path / 'frames.csv').write_text('frametime\n11\n' + cell + ',x\n')
                self.assertEqual(frames(path / 'frames.csv'), [])
            (path / 'idle.jsonl').write_text((json.dumps(dict(created=0, private=2**20)) + '\n') * 3)
            with contextlib.redirect_stdout(io.StringIO()) as output:
                self.assertTrue(report(root, 'linux', False))
            self.assertIn('tauri=missing(n=2)', output.getvalue())
            self.assertIn('received MISSING', output.getvalue())


if __name__ == '__main__':
    unittest.main()
