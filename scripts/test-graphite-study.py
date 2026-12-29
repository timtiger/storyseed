"""Offline controls. Supply a StorySeed binary to include real rendering tests."""
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

import cv2 as cv
import numpy as np

from graphite_paths import Settings, density, passes, trace
from graphite_refine import coverage, rebalance, refine, touch_up
from graphite_study import diagnostics, existing_plan, map_tones, paper_color, proof, reference, replay, study
from graphite_trace import checkpoints, trace as export_trace
from graphite_align import align, coordinates, move_points, with_points


BINARY = Path(sys.argv.pop(1)).resolve(strict=True) if len(sys.argv) > 1 and not sys.argv[1].startswith('-') else None


def sample():
    y, x = np.indices((180, 240))
    # Analytic test target: sloping bar and a gently shaded ellipse.
    radius = ((x-110)/67)**2 + ((y-82)/52)**2
    return (225 - 95*np.clip(1-radius, 0, 1) - 60*np.exp(-.06*(y-.38*x-45)**2)).astype(np.uint8)


def png(gray):
    return cv.imencode('.png', gray)[1].tobytes()


def mark(alpha=.6):
    return dict(brush='graphite', color='#241B18', width=4, opacity=alpha,
                points=[[0, 3], [39, 3], [79, 3]], pressure=[.2, .7, .2])


class PathTests(unittest.TestCase):
    def test_collapsed_segment_restores_previous_path(self):
        stroke = mark()
        self.assertEqual(with_points(stroke, [[0, 2], [18, 4], [18, 4]]), stroke)
        changed = [[0, 2], [18, 4], [18, 4.01]]
        self.assertEqual(with_points(stroke, changed), dict(stroke, points=changed))

    def test_tonal_range_is_explicit_and_monotone(self):
        source = np.tile(np.arange(256, dtype=np.uint8), (64, 1))
        mapped = map_tones(source, 234, 58, .72)
        self.assertEqual((mapped.min(), mapped.max()), (58, 234))
        self.assertTrue((np.diff(mapped.astype(int)) >= 0).all())
        self.assertGreater(mapped[0, 80], map_tones(source, 234, 58, 1.)[0, 80])
        for floor, exponent in ((25, 1), (234, .8), (42, 0), (58, float('nan'))):
            with self.assertRaises(ValueError):
                map_tones(source, 234, floor, exponent)
        with self.assertRaises(ValueError):
            map_tones(source*0, 234, 58, .72)

    def test_crossed_pencil_passes_cover_light_regions(self):
        # Heavy shadow at left, subtle shading at right. No face detection.
        gray = np.full((300, 420), 50, np.uint8)
        gray[:, 285:] = 192
        stream = passes(gray, 234, 350, np.random.default_rng(762), Settings(crosshatch=True))
        batch = next(stream)
        if batch[0] == 'lines':
            batch = stream.send(np.full_like(gray, 234))
        self.assertEqual(batch[0], 'body')
        self.assertLessEqual(len(batch[1]), 350)
        self.assertTrue(any(x > 340 for mark in batch[1] for x, y in mark['points']))
        self.assertTrue(any(x < 130 for mark in batch[1] for x, y in mark['points']))
        blank = np.full((100, 64), 240, np.uint8)
        self.assertEqual(list(passes(blank, 240, 91, np.random.default_rng(1), Settings(crosshatch=True))), [])

    def test_small_displacements_are_bounded_and_directional(self):
        y, x = np.indices((80, 80), dtype=np.float32)
        original = [dict(mark(), points=[[20, 5], [20, 40], [20, 68]]),
                    dict(mark(), points=[[60, 5], [60, 40], [60, 68]])]
        def rails(a, b):
            return 220 - 130*np.exp(-((x-a)/2)**2) - 130*np.exp(-((x-b)/2)**2)
        base = coordinates(original)
        current = original
        # Force the same proposal repeatedly to exercise the cumulative cap.
        for i in range(12):
            current = move_points(current, rails(22, 58), rails(20, 60), base)
        dx, dy = (coordinates(current)-base).T
        self.assertTrue(np.all(dx[:3] > 0) and np.all(dx[3:] < 0))
        self.assertLessEqual(np.max(np.hypot(dx, dy)), 2.)
        self.assertTrue(np.all(dy == 0))
        self.assertTrue(np.array_equal(base, coordinates(original)))
        self.assertEqual(move_points(original, y, y, base), original)

    def test_bad_alignment_rejected(self):
        doc = dict(strokes=[mark()])
        gray = sample()
        data = png(gray)
        self.assertEqual(align(dict(strokes=[]), data, gray, 225, 3, None)[2], [])
        output, image, history = align(doc, data, gray, 225, 3, lambda p: png(np.zeros_like(gray)))
        self.assertEqual((output, image), (doc, data))
        self.assertEqual(len(history), 1)
        self.assertFalse(history[0]['accepted'])

    def test_frame_boundaries(self):
        plan = dict(strokes=[mark()]*21, groups=dict(lines=0, body=9, form=10, depth=20))
        self.assertEqual(checkpoints(plan, 10), [1, 2, 3, 4, 5, 6, 9, 10, 20, 21])
        self.assertEqual(checkpoints(plan, 1), list(range(1, 22)))
        with self.assertRaises(ValueError):
            checkpoints(plan, 0)
        with self.assertRaises(ValueError):
            checkpoints(dict(strokes=[]), 5)

    def test_black_white_gaps_preserve_local_average(self):
        bars = np.array([[41, 219]], dtype=np.uint8)
        flat = np.array([[130, 130]], dtype=np.uint8)
        self.assertAlmostEqual(float(coverage(bars, 219).mean()), float(coverage(flat, 219).mean()), places=6)
        self.assertGreater(density(bars, 219).mean(), density(flat, 219).mean())

    def test_trace_ignores_axis_sign(self):
        ink = np.ones((28, 48), np.float32)
        tangent = np.zeros_like(ink)
        tangent[:, 25:] = np.pi
        path = trace((21, 13), tangent, ink, 2, 8, .2, True)
        self.assertEqual(len(path), 17)
        np.testing.assert_allclose(path, [[x, 13] for x in range(5, 38, 2)], atol=.001)

    def test_blank_needs_no_marks(self):
        self.assertEqual(list(passes(np.full((90, 160), 225, np.uint8), 225, 500, np.random.default_rng(3))), [])

    def test_per_pass_feedback(self):
        gray = sample()
        stream = passes(gray, 225, 90, np.random.default_rng(1))
        name, batch = next(stream)
        self.assertGreater(len(batch), 0)
        self.assertLessEqual(len(batch), 90)
        with self.assertRaises(StopIteration):
            stream.send(np.zeros_like(gray))

    def test_pressure_tracks_target_without_moving_points(self):
        flat = np.full((16, 80), 150, np.uint8)
        gray = flat.copy()
        gray[:, :30] = 75
        gray[:, 50:] = 230
        strokes = [mark(), mark(.2)]
        updated = rebalance(strokes, density(gray, 225), density(flat, 225))
        self.assertEqual(strokes, [mark(), mark(.2)])
        for old, new in zip(strokes, updated):
            self.assertEqual(new['points'], old['points'])
            self.assertGreater(new['pressure'][0], new['pressure'][-1])
            self.assertTrue(all(0 < x <= 1 for x in new['pressure'] + [new['opacity']]))

    def test_no_mutation_when_proof_worsens(self):
        gray = sample()
        doc = dict(strokes=[mark()])
        before = png(gray)
        result, data, history = refine(doc, before, gray, 225, 4, lambda p: png(np.zeros_like(gray)))
        self.assertEqual(data, before)
        self.assertIs(result, doc)
        self.assertFalse(history[-1]['accepted'])
        self.assertEqual(len(history), 2)

    def test_diagnostic_direction_and_coordinates(self):
        blank = np.full((181, 241), 225, np.uint8)
        spot = blank.copy()
        spot[80:110, 112:148] = 75
        report = diagnostics(spot, 225, png(blank))
        hot = report['hotspots'][0]
        self.assertEqual(hot['hint'], 'check_missing_marks')
        x, y, w, h = hot['canvas_xywh']
        self.assertTrue(100 <= x+w/2 <= 155 and 70 <= y+h/2 <= 120)
        opposite = diagnostics(blank, 225, png(spot))
        self.assertEqual(opposite['hotspots'][0]['hint'], 'check_excess_pressure')
        self.assertIsNone(opposite['total']['tone_mae'])
        self.assertFalse(diagnostics(spot, 225, png(spot))['hotspots'])

    def test_rejected_extras_leave_plan_intact(self):
        gray = sample()
        doc = dict(strokes=[mark()])
        blank = png(np.full_like(gray, 225))
        result, data, log = touch_up(doc, blank, gray, 225, 35, lambda p: blank, Settings())
        self.assertIs(result, doc)
        self.assertEqual(data, blank)
        self.assertTrue(log)
        self.assertFalse(any(r['accepted'] for r in log))
        self.assertTrue(all(r['count'] <= 35 for r in log))

    def test_crop_validation_and_alpha(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / '样图.png'
            path.write_bytes(png(sample()))
            gray, paper = reference(path, [20, 30, 200, 100], 160, None)
            self.assertEqual(gray.shape, (80, 160))
            self.assertEqual(paper, int(np.percentile(gray, 85)))
            for box in [[0, 0, 241, 180], [-1, 0, 90, 90], [0, 0, 2, 180]]:
                with self.assertRaises(ValueError):
                    reference(path, box, 160, None)
            path.write_bytes(png(np.zeros((80, 80, 4), np.uint8)))
            with self.assertRaises(ValueError):
                reference(path, None, 160, None)

    def test_reject_incompatible_plan(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / 'plan.json'
            doc = dict(canvas=dict(width=240, height=180, background='#E1E1E1'), strokes=[mark()])
            path.write_text(json.dumps(doc))
            self.assertEqual(existing_plan(path)[1:], (240, 225))
            doc['strokes'][0]['pressure'] = [.2]
            path.write_text(json.dumps(doc))
            with self.assertRaises(ValueError):
                existing_plan(path)

    def test_uniform_paper_tint_uses_only_crop(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / 'paper.png'
            bgr = np.zeros((100, 210, 3), np.uint8)
            bgr[:, :90] = [182, 202, 220]
            bgr[:, 90:] = [220, 202, 182]
            path.write_bytes(png(bgr))
            _, paper = reference(path, [0, 0, 90, 100], 100, None)
            tint = paper_color(path, [0, 0, 90, 100], paper)
            self.assertEqual(tint, '#DCCAB6')
            self.assertEqual(paper_color(path, None, 250), '#FAFAFA')
            doc = dict(canvas=dict(width=90, height=100, background=tint), strokes=[])
            plan = path.with_suffix('.json')
            plan.write_text(json.dumps(doc))
            self.assertEqual(existing_plan(plan)[2], paper)


@unittest.skipUnless(BINARY, 'pass StorySeed executable to run integration tests')
class EngineTests(unittest.TestCase):
    def test_crosshatching_is_repeatable_and_replays(self):
        gray = map_tones(sample(), 234, 58, .72)
        settings = Settings(crosshatch=True)
        doc, rendered = study(BINARY, gray, 234, 204, 762, settings)
        self.assertEqual((doc, rendered), study(BINARY, gray, 234, 204, 762, settings))
        self.assertTrue(0 < len(doc['strokes']) <= 204)
        self.assertEqual(proof(BINARY, doc), rendered)

    def test_trace_includes_real_frames_and_escaped_title(self):
        plan, png_bytes = study(BINARY, sample(), 225, 81, 762, Settings())
        with tempfile.TemporaryDirectory() as folder:
            base = Path(folder)
            recipe, out, expected = base/'plan.json', base/'paths', base/'expected.png'
            expected.write_bytes(png_bytes)
            recipe.write_text(json.dumps(plan))
            attack = '</script><div>invalid</div>'
            _, count = export_trace(BINARY, recipe, out, 14, expected, attack)
            self.assertEqual(count, len(checkpoints(plan, 14)))
            self.assertNotIn(attack, (out/'index.html').read_text(encoding='utf8'))
            for n in [1, 6, 14, len(plan['strokes'])]:
                self.assertEqual((out/'frames'/f'{n}.png').read_bytes(),
                                 proof(BINARY, dict(plan, strokes=plan['strokes'][:n])))
            with self.assertRaises(FileExistsError):
                export_trace(BINARY, recipe, out)

    def test_study_and_replay(self):
        gray = sample()
        def trial():
            return study(BINARY, gray, 225, 120, 81, Settings())
        doc, raw = trial()
        self.assertEqual((doc, raw), trial())
        self.assertTrue(0 < len(doc['strokes']) <= 120)
        self.assertEqual(set(doc), {'strokes', 'groups', 'canvas'})
        for s in doc['strokes']:
            self.assertEqual(s['brush'], 'graphite')
            self.assertEqual(len(s['pressure']), len(s['points']))
            self.assertTrue(all(0 <= x < 240 and 0 <= y < 180 for x, y in s['points']))
        revised, final, history = refine(doc, raw, gray, 225, 3, lambda p: proof(BINARY, p))
        self.assertLess(min(h['loss'] for h in history), history[0]['loss'])
        self.assertEqual([s['points'] for s in doc['strokes']], [s['points'] for s in revised['strokes']])
        extra, _, changes = touch_up(revised, final, gray, 225, 30, lambda p: proof(BINARY, p), Settings())
        self.assertEqual(extra['strokes'][:len(doc['strokes'])], revised['strokes'])
        self.assertLessEqual(len(extra['strokes']) - len(doc['strokes']), 30)
        self.assertTrue(all(c['loss'] < c['before'] for c in changes if c['accepted']))
        with tempfile.TemporaryDirectory() as folder:
            project = Path(folder) / 'Study'
            self.assertEqual(final, replay(BINARY, revised, project))
            with self.assertRaises(FileExistsError):
                replay(BINARY, revised, project)

    def test_cli_replay_without_scan_or_site_packages(self):
        script = str(Path(__file__).with_name('graphite_study.py'))
        with tempfile.TemporaryDirectory() as folder:
            p = Path(folder)
            source = p / 'target.png'
            source.write_bytes(png(sample()))
            def run(*args):
                subprocess.run([sys.executable, *args], check=True, stdout=subprocess.PIPE)
            run(script, BINARY, source, p/'A', '--side', '240', '--budget', '97', '--rounds', '0')
            run(script, BINARY, source, p/'B', '--from-plan', p/'A/plan.json')
            run(script, BINARY, source, p/'D', '--from-plan', p/'B/plan.json', '--rounds', '0', '--align', '3')
            history = json.loads((p/'D/diagnostics.json').read_text())['alignment']
            self.assertTrue(history)
            self.assertTrue(all(h['max_px'] <= 2 and (h['loss'] < h['before']) == h['accepted'] for h in history))
            self.assertEqual((p/'D/before-align.png').read_bytes(), (p/'B/Study/exports/study.png').read_bytes())
            run(script, BINARY, source, p/'C', '--side', '240', '--budget', '60', '--match-paper',
                '--extra', '44', '--polish', '2')
            diagnostics = json.loads((p/'C/diagnostics.json').read_text())
            self.assertEqual(diagnostics['signal'], 'coverage')
            self.assertLessEqual(diagnostics['strokes'], 104)
            self.assertTrue(diagnostics['polish'])
            self.assertLessEqual(len(diagnostics['polish']), 3)
            source.unlink()
            run('-S', script, BINARY, p/'B/plan.json', p/'Replay', '--replay')
            self.assertEqual((p/'B/Study/exports/study.png').read_bytes(), (p/'Replay/exports/study.png').read_bytes())


if __name__ == '__main__':
    unittest.main()
