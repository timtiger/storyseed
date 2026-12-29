"""Synthetic controls for the standalone graphite diagnostics."""
import json
from pathlib import Path
import tempfile
import unittest

import cv2 as cv
import numpy as np

from assess_graphite import analyze, evaluate, features, load_image, placement_probe, write_report


class GraphiteTests(unittest.TestCase):
    def setUp(self):
        self.blank = np.zeros((120, 120), np.uint8)
        self.lines = self.blank.copy()
        self.lines[15:105, 20:105:10] = 200
        self.ref = features(self.lines)

    def test_self(self):
        scores, delta = evaluate(self.ref, self.ref, {})
        self.assertFalse(delta.any())
        self.assertEqual(scores["hotspots"], [])
        for key in ["tone_mae", "detail_mae", "broad_mae", "extra_on_paper"]:
            self.assertEqual(scores["total"][key], 0)
        for key in ["direction_15_pct", "edge_recall_pct", "edge_precision_pct"]:
            self.assertEqual(scores["total"][key], 100)

    def test_blank_and_omissions(self):
        scores, delta = evaluate(self.ref, features(self.blank), {})
        total = scores["total"]
        self.assertEqual(total["direction_15_pct"], 0)
        self.assertEqual(total["edge_recall_pct"], 0)
        self.assertIsNone(total["edge_precision_pct"])
        self.assertEqual(total["tone_mae"], total["lighter"])
        self.assertLess(delta.min(), 0)

    def test_extra_mark(self):
        image = self.blank.copy()
        image[41:61, 64:84] = 120
        scores, delta = evaluate(features(self.blank), features(image), {})
        self.assertIsNone(scores["total"]["tone_mae"])
        self.assertIsNone(scores["total"]["direction_15_pct"])
        self.assertGreater(scores["total"]["extra_on_paper"], 0)
        self.assertGreater(delta.max(), 0)
        self.assertEqual(scores["hotspots"][0]["box"], [64, 41, 20, 20])

    def test_rotation_and_blur(self):
        rotated = features(self.lines.T)
        scores, _ = evaluate(self.ref, rotated, {"center": [30, 30, 60, 60]})
        self.assertEqual(scores["regions"]["center"]["direction_15_pct"], 0)
        blurred = features(cv.GaussianBlur(self.lines, (0, 0), 3))
        scores, _ = evaluate(self.ref, blurred, {})
        self.assertGreater(scores["total"]["detail_mae"], scores["total"]["broad_mae"])

    def test_offset_probe_never_replaces_reported_error(self):
        shifted = features(np.roll(self.lines, 1, axis=1))
        boxes = {"near": [24, 24, 70, 70], "boundary": [0, 0, 10, 10]}
        scores, _ = evaluate(self.ref, shifted, boxes)
        sample = placement_probe(self.ref, shifted, boxes)
        self.assertNotIn("boundary", sample)
        self.assertEqual(len(sample["near"]), 25)
        self.assertGreater(scores["regions"]["near"]["tone_mae"], 0)
        self.assertAlmostEqual(scores["regions"]["near"]["tone_mae"], sample["near"][12], 4)
        diff = sample["near"] - placement_probe(self.ref, self.ref, boxes)["near"]
        self.assertLess(diff.min(), 0)
        self.assertGreater(diff.max(), 0)

    def test_alignment_and_normalization(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            def read(image, **options):
                (root / "x.png").write_bytes(cv.imencode(".png", image)[1].tobytes())
                return load_image(root, dict(path="x.png", **options), [120, 120])[0]
            self.assertTrue(np.array_equal(read(220-self.lines, paper=220), self.lines))
            rgba = cv.cvtColor(255-self.lines, cv.COLOR_GRAY2BGRA)
            self.assertTrue(np.array_equal(read(rgba), self.lines))
            rgba[:, :, 3] = 0
            self.assertFalse(read(rgba).any())
            for box in ([1, 0, 120, 120], [0, 0, 60, 120], [-1, 1, 16, 16]):
                with self.assertRaises(ValueError):
                    read(self.lines, crop=box)

    def test_report(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "画.png").write_bytes(cv.imencode(".png", 255-self.lines)[1].tobytes())
            spec = {"name": "</script><img>", "path": "画.png"}
            case = dict(size=[120, 120], reference=spec, studies=[spec])
            path = root / "case.json"
            path.write_text(json.dumps(case), encoding="utf8")
            write_report(path, root / "out")
            page = (root / "out/index.html").read_text(encoding="utf8")
            self.assertNotIn(spec["name"], page)
            self.assertIn("data:image/png;base64,", page)
            self.assertNotIn("/*DATA*/", page)
            with self.assertRaises(FileExistsError):
                write_report(path, root / "out")
            with self.assertRaises(ValueError):
                analyze(dict(case, studies=[]), root)


if __name__ == "__main__":
    unittest.main()
