"""Run offline with python -S scripts/test-graphite-fixed.py."""
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

from graphite_fixed import check


def example():
    return dict(canvas=dict(width=10, height=10, background='#FFFFFF'), strokes=[
        dict(brush='graphite', width=1, opacity=0.5, pressure=[0.2, 0.8, 1],
             points=[[1, 1], [4, 5], [4, 7]]),
        dict(brush='graphite', width=2, opacity=1, pressure=[0.5, 0.5],
             points=[[7, 3], [7, 4]])])


class FixedPen(unittest.TestCase):
    def test_centered_fit_preserves_order_and_direction(self):
        report, motion = check(example(), (40, 20))
        self.assertEqual(motion['paths_mm'], [[(12, 2), (18, 10), (18, 14)], [(24, 6), (24, 8)]])
        self.assertEqual(report['draw_mm'], 16)
        self.assertEqual(report['between_strokes_mm'], 10)
        self.assertEqual(report['lower_lift_cycles'], 2)
        self.assertEqual(report['discarded_digital_controls']['strokes_with_varying_pressure'], 1)
        self.assertFalse(report['hardware_tested'])

    def test_digital_properties_do_not_change_motion(self):
        plan = example()
        _, original = check(plan)
        plan['strokes'][0].update(width=7, opacity=0.3, pressure=[1, 1, 1], grain=0.5, hand=0.7)
        self.assertEqual(check(plan)[1], original)

    def test_pen_radius_includes_round_caps(self):
        plan = example()
        plan['strokes'][0]['points'][0] = [0, 0]
        report, motion = check(plan, (10, 10), 0.3)
        self.assertIsNone(motion)
        self.assertEqual(report['min_ink_clearance_mm'], -0.15)
        self.assertEqual(report['review_strokes_1_based']['ink_outside_area'], [1])
        report, motion = check(plan, (10, 10), 0.3, inset=0.15)
        self.assertEqual(report['min_ink_clearance_mm'], 0)
        self.assertEqual(len(motion['paths_mm']), 2)

    def test_dot_like_stroke_needs_review(self):
        report, motion = check(example(), (10, 10), 1)
        self.assertIsNone(motion)
        self.assertEqual(report['review_strokes_1_based']['length_at_most_pen_width'], [2])

    def test_invalid_dimensions(self):
        for args in [dict(area=(0, 1)), dict(pen=float('nan')), dict(pen=0),
                     dict(inset=-1), dict(inset=75), dict(area=(2, 2), pen=3)]:
            with self.subTest(args=args), self.assertRaises(ValueError):
                check(example(), **args)

    def test_bad_stroke_has_location(self):
        for fields in [dict(points=[[1, 1], [1, 1]]), dict(points=[[1, 1], [11, 1]]),
                       dict(points=[[1, 1], [float('inf'), 2]]), dict(brush='image'),
                       dict(pressure=[0, True]), dict(pressure=[0]), dict(pressure=[0, 1.1]),
                       dict(opacity=0), dict(width=-1)]:
            plan = example()
            plan['strokes'][1].update(fields)
            with self.subTest(fields=fields), self.assertRaisesRegex(ValueError, 'stroke 2'):
                check(plan)

    def test_reject_empty_and_non_solid(self):
        plan = example()
        plan['canvas']['background'] = 'paper.png'
        for invalid in [plan, dict(example(), strokes=[]), None]:
            with self.assertRaises(ValueError):
                check(invalid)

    def test_cli_review_and_no_overwrite(self):
        with tempfile.TemporaryDirectory() as folder:
            source, target = (Path(folder) / name for name in ('plan.json', 'motion.json'))
            source.write_text(json.dumps(example()), encoding='utf8')
            cmd = [sys.executable, '-S', Path(__file__).with_name('graphite_fixed.py'),
                   source, '--motion', target]
            result = subprocess.run([*cmd, '--pen-mm', '15'], capture_output=True)
            self.assertEqual(result.returncode, 1)
            self.assertFalse(target.exists())
            subprocess.run(cmd, check=True, capture_output=True)
            saved = target.read_bytes()
            self.assertEqual(len(json.loads(saved)['paths_mm']), 2)
            self.assertEqual(subprocess.run([*cmd, '--inset-mm', '1'], capture_output=True).returncode, 2)
            self.assertEqual(target.read_bytes(), saved)


if __name__ == '__main__':
    unittest.main()
