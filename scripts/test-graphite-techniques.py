"""Run with an optional StorySeed executable for actual replay checks."""
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

import cv2 as cv
import numpy as np

from graphite_techniques import shortlist, rank, compete, ROUTES
from graphite_scene import scene, PAPER
from graphite_evidence import index

BINARY = Path(sys.argv.pop(1)).resolve(strict=True) if len(sys.argv) > 1 and not sys.argv[1].startswith('-') else None


class Selection(unittest.TestCase):
    def test_evidence_deduplicates_and_separates_seeds(self):
        run = dict(policy='test', finish='line', paper=PAPER, shape_hw=[80, 80], target_sha256='abc',
                   rounds=2, budget=30, seed=1, source=dict(kind='scan@1'), png_sha256='a',
                   selected='flow@1', trials=[dict(id='flow@1', settings={}, score=1)])
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / 'run.json'
            db = Path(tmp) / 'study.sqlite'
            path.write_text(json.dumps(run))
            self.assertEqual(index(db, [path, path])['added'], 1)
            path.write_text(json.dumps(dict(run, seed=2)))
            row = index(db, [path])['groups'][0]
            self.assertEqual((row['runs'], row['targets']), (2, 1))
            path.write_text(json.dumps(dict(run, png_sha256='different')))
            with self.assertRaises(ValueError):
                index(db, [path])

    def test_intent_changes_choice(self):
        a = dict(broad_mae=1, tone_mae=2, detail_mae=4, extra_on_paper=1)
        b = dict(broad_mae=6, tone_mae=5, detail_mae=1, extra_on_paper=0)
        self.assertLess(rank('shaded', a), rank('shaded', b))
        self.assertGreater(rank('line', a), rank('line', b))
        self.assertGreater(rank('line', dict(b, extra_on_paper=5)), rank('line', b))
        self.assertEqual(rank('line', dict(b, extra_on_paper=None)), rank('line', b))

    def test_missing_edges_and_blur(self):
        good = dict(broad_mae=1, tone_mae=2, detail_mae=1, extra_on_paper=0,
                    edge_recall_pct=92, edge_precision_pct=91)
        lost = dict(good, edge_recall_pct=0, edge_precision_pct=None)
        self.assertGreater(rank('line', lost), rank('line', good))
        smooth = dict(good, broad_mae=0, tone_mae=1, detail_mae=6)
        self.assertGreater(rank('shaded', smooth), rank('shaded', good))

    def test_bounded(self):
        for goal in ('shaded', 'line'):
            choices = shortlist(goal)
            self.assertEqual(len(set(choices)), 2)
            self.assertEqual(choices, shortlist(goal))
        with self.assertRaises(ValueError):
            shortlist('oil')
        with patch.dict(ROUTES, line=ROUTES['line'] * 2):
            with self.assertRaises(ValueError):
                shortlist('line')

    def test_tie_stays_in_declared_order(self):
        metrics = dict(tone_mae=2, broad_mae=1, detail_mae=3, extra_on_paper=0, reference_area_px=100)
        with patch('graphite_techniques.study', return_value=({'strokes': [{}]}, b'png')), \
             patch('graphite_techniques.refine', return_value=({}, b'png', [])), \
             patch('graphite_techniques.diagnostics', return_value=dict(total=metrics, hotspots=[])):
            for goal in ('line', 'shaded'):
                _, _, run = compete(None, np.full((80, 80), 120, np.uint8), PAPER, goal, 30, 7)
                self.assertEqual(run['selected'], shortlist(goal)[0].id)

    def test_no_signal(self):
        for v in (234, 233):
            with self.assertRaises(ValueError):
                compete(None, np.full((100, 100), v, np.uint8), 234, 'line', 100, 1)

    def test_input(self):
        for bad in ([], ['peach'], ['pear'] * 4, 'pear'):
            with self.assertRaises(ValueError):
                scene(bad, 'left', 'line')
        with self.assertRaises(ValueError):
            scene(['pear'], 'below', 'line')

    def test_light_and_style(self):
        a = scene(['apple'], 'left', 'shaded')
        b = scene(['apple'], 'right', 'shaded')
        c = scene(['apple'], 'left', 'line')
        self.assertEqual(a.dtype, np.uint8)
        self.assertGreater(np.mean(c), np.mean(a))
        left = np.s_[:, :a.shape[1]//2]
        self.assertGreater(a[left].mean(), b[left].mean())
        np.testing.assert_array_equal(a, scene(['apple'], 'left', 'shaded'))
        self.assertFalse(np.array_equal(a, scene(['apple', 'pear'], 'left', 'shaded')))

    @unittest.skipUnless(BINARY, 'pass StorySeed binary')
    def test_replay_and_record(self):
        from graphite_create import create
        from graphite_study import proof
        with tempfile.TemporaryDirectory() as temp:
            folder = Path(temp) / 'case'
            spec = dict(fruits=['pear', 'plum'], light='left', finish='shaded')
            result = create(BINARY, folder, **spec)
            run = json.loads((folder/'run.json').read_text(encoding='utf-8'))
            self.assertEqual(len(run['trials']), 2)
            self.assertEqual(min(run['trials'], key=lambda t: t['score'])['id'], result['technique'])
            doc = json.loads((folder/'plan.json').read_text(encoding='utf-8'))
            self.assertTrue(0 < len(doc['strokes']) <= run['budget'])
            self.assertEqual(proof(BINARY, doc), Path(result['image']).read_bytes())
            with self.assertRaises(FileExistsError):
                create(BINARY, folder, **spec)
            scan = Path(temp) / 'same.png'
            scan.write_bytes(cv.imencode('.png', scene(**spec))[1].tobytes())
            other = create(BINARY, Path(temp) / 'scan', scan=scan, paper=PAPER)
            second = json.loads(Path(other['record']).read_text(encoding='utf-8'))
            for key in ('target_sha256', 'trials', 'selected', 'png_sha256'):
                self.assertEqual(run[key], second[key])


if __name__ == '__main__':
    unittest.main()
