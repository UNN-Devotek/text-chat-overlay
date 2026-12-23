import contextlib
import io
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

from report import compare, delivery, frames, report
from sample import Tree, rollup, stat


class Performance(unittest.TestCase):
    def test_proc(self):
        self.assertEqual(stat('4 (a ) b) S 3 ' + '0 ' * 9 + '12 13 ' + '0 ' * 6 + '91'), (3, 91, 25))
        self.assertEqual(rollup(['Private_Clean: 1 kB', 'Private_Dirty: 2 kB',
                                 'Pss: 5 kB', 'Rss: 9 kB']),
                         dict(private=3072, pss=5120, rss=9216))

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

    def test_targets(self):
        self.assertEqual(compare('shellCommit_ms', [(100, 70)] * 3), 'PASS')
        self.assertEqual(compare('inputReady_ms', [(100, 71)] * 3), 'FAIL target')
        self.assertEqual(compare('idle.mean_cpu', [(.1, .2)] * 3), 'PASS CPU exception')
        self.assertEqual(compare('hidden.mean_cpu', [(6, 4)] * 3), 'FAIL limit')
        self.assertEqual(compare('frames.p99_ms', [(12, 11, 10)] * 3), 'FAIL game')
        self.assertEqual(compare('burst.ms', [(10, 4), (5, 7), (5, 4)]), 'INCONCLUSIVE')
        self.assertEqual(compare('busy.mean_cpu', [(None, .1)] * 3), 'MISSING')

    def test_delivery(self):
        events = []
        for seq in range(121, 281):
            events.append(dict(mark='receive', sequence=seq, last=str(seq), time=seq))
            if not 151 <= seq < 250:
                events.append(dict(mark='rangeCommit', last=str(seq), time=seq + 5))
        self.assertEqual(delivery(events), ([5] * 60, [104]))
        self.assertEqual(delivery(events + [events[0]]), ([], []))

    def test_incomplete_session(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            path = root / '1' / 'tauri'
            path.mkdir(parents=True)
            (path / 'frames.csv').write_text('hardware\nfps,frametime\n90,11\n100,10\n')
            self.assertEqual(frames(path / 'frames.csv'), [11, 10])
            (path / 'idle.jsonl').write_text((json.dumps(dict(created=0, private=2**20)) + '\n') * 3)
            with contextlib.redirect_stdout(io.StringIO()) as output:
                self.assertTrue(report(root, 'linux', False))
            self.assertIn('tauri=missing(n=2)', output.getvalue())
            self.assertIn('inputReady_ms MISSING', output.getvalue())


if __name__ == '__main__':
    unittest.main()
