"""Regression tests for guide-driven graphite plans, no scan or MCP required."""
import json
from pathlib import Path
import unittest

from graphite_bands import plan
from graphite_fixed import check


class BandsTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        guide = Path(__file__).resolve().parents[1] / 'docs/examples/manet-bands.json'
        cls.guide = json.loads(guide.read_text(encoding='utf-8-sig'))

    def test_pairs_share_a_pool(self):
        for seed in (139, 762, 1027):
            with self.subTest(seed=seed):
                pool = plan(self.guide, 1200, seed)
                self.assertEqual(pool, plan(self.guide, 1200, seed, False))
                for size in (300, 600):
                    draft = plan(self.guide, size, seed)
                    self.assertEqual(len(draft['strokes']), size)
                    self.assertEqual(draft['strokes'][:30], pool['strokes'][:30])
                    self.assertNotEqual(draft, plan(self.guide, size, seed, False))
                    self.assertEqual(draft, plan(self.guide, size, seed))

    def test_physical_controls(self):
        draft = plan(self.guide)
        report, motion = check(draft, inset=1)
        self.assertEqual(report['geometry'], 'clear')
        self.assertEqual(len(motion['paths_mm']), 600)
        self.assertGreater(report['shortest_stroke_mm'], 4)
        self.assertEqual({s['width'] for s in draft['strokes']}, {2.54545})
        self.assertEqual({v for s in draft['strokes'] for v in s['pressure']}, {.9})

    def test_bad_guides_and_budgets(self):
        for n in (29, 1201):
            with self.assertRaises(ValueError):
                plan(self.guide, n)
        for coords in ([4, 3, 4, 3], [10, 20, 30], [-40, 40, -80, 80]):
            bad = dict(self.guide, bands={'broken': [[1, 2, *coords]]})
            with self.assertRaises(ValueError):
                plan(bad)


if __name__ == '__main__':
    unittest.main()
