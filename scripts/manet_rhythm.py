"""Four graphite paths. Factorial spacing, endpoint stagger and pressure study.
python scripts/manet_rhythm.py zzbuild/release/storyseed.exe output/masters/manet NEW_OUTPUT
"""
import argparse
import itertools
import json
from pathlib import Path

import cv2
import numpy as np

from graphite_study import proof, replay
from manet_returns import SAMPLES, distances, gray, ribbon
from manet_contact import force_mean, write

PATCH = slice(545, 735), slice(355, 615)
FOUR = slice(493, 497)
# Turn landmarks for two broad sweeps, then two accents. Pair adjacent passes;
# let the outermost one open out. The scan never enters path generation.
XS = [
    [372, 398, 384, 416, 412, 442, 435, 463],
    [507, 494, 519, 545, 530, 555, 570, 575, 594],
    [370, 393, 380, 414, 406, 438, 439, 462, 460],
    [503, 496, 506, 519, 531, 545, 538, 555, 574, 577, 582, 598],
]
YS = [
    [695, 576, 682, 563, 673, 598, 691, 617],
    [703, 572, 699, 592, 714, 644, 693, 617, 686],
    [700, 585, 696, 557, 676, 594, 694, 585, 683],
    [686, 565, 709, 620, 710, 581, 723, 661, 696, 615, 711, 647],
]
# Relative weight of each traverse. Shift emphasis towards the lower end.
BEATS = [
    [1.2, .8, 1.05, 1, .7, 1.25, .9],
    [1, .86, .73, 1.15, 1.1, .55, 1.24, .84],
    [1.25, .9, 1, 1.09, .75, 1.28, .8, .72],
    [1.16, 1.04, .52, .96, 1.18, 1.12, .5, .77, 1.28, 1, .62],
]


def length(a):
    return np.linalg.norm(np.diff(a, axis=0), axis=1).sum()


def variants(old):
    yield '000', old
    for x, y, p in itertools.product((0, 1), repeat=3):
        if not (x or y or p):
            continue
        marks = []
        for i, stroke in enumerate(old):
            guides = stroke['points'][::SAMPLES]
            if len(guides) != len(XS[i]) or len(guides) != len(YS[i]):
                raise ValueError('unexpected guide count')
            knots = [(XS[i][j] if x else u, YS[i][j] if y else v)
                     for j, (u, v) in enumerate(guides)]
            points, load = ribbon(knots, 'pressure')
            if p:
                # sin² envelope has zero slope at each turn. The pencil stays down.
                phase = np.arange(len(points)-1) % SAMPLES / SAMPLES
                sign = np.repeat(np.sign(np.diff(np.asarray(knots)[:, 1])), SAMPLES)
                weight = np.repeat(BEATS[i], SAMPLES)
                w = .10 + .47 * np.sin(np.pi*phase)**2 * weight * (1+.78*sign*(2*phase-1))
                w = np.append(w, .10)
                load = (.4 * w / force_mean(points, w)).round(5).tolist()
            marks.append(dict(stroke, points=points, pressure=load))
        yield f'{x}{y}{p}', marks
    # Translation control matches the mean displacement of the turn landmarks
    # per path, without changing the original lengths, gaps or forces.
    shifted = []
    for i, stroke in enumerate(old):
        dy = np.mean(YS[i])-np.mean(np.asarray(stroke['points'][::SAMPLES])[:, 1])
        shifted.append(dict(stroke, points=[[u, round(v+dy, 3)] for u,v in stroke['points']]))
    yield 'shift', shifted
    # Match both landmark centroids. Also compare against retaining the new
    # spacing at the old path length, around the new centroid.
    translated, matched, expanded = [], [], []
    for i, stroke in enumerate(old):
        xy = np.array(stroke['points'])
        centre = np.array([np.mean(XS[i]), np.mean(YS[i])])
        delta = centre - xy[::SAMPLES].mean(axis=0)
        translated.append(dict(stroke, points=(xy+delta).round(3).tolist()))
        moved, p = ribbon(list(zip(XS[i], YS[i])), 'pressure')
        scaled = centre + (np.array(moved)-centre)*length(xy)/length(moved)
        matched.append(dict(stroke, points=scaled.round(3).tolist(), pressure=p))
        # Keep the translated horizontal spacing fixed. Adjust the vertical
        # span alone to match the new drawing distance, even on slanted lines.
        lo, hi = 0., 3.
        for _ in range(40):
            scale = (lo+hi)/2
            large = centre + (xy-xy[::SAMPLES].mean(axis=0))*[1., scale]
            if length(large) < length(moved):
                lo = scale
            else:
                hi = scale
        if abs(length(large)-length(moved)) > .001:
            raise ValueError('unreachable distance')
        p = np.array(stroke['pressure'])
        p = (.4*p/force_mean(large, p)).round(5).tolist()
        expanded.append(dict(stroke, points=large.round(3).tolist(), pressure=p))
    yield 'centre', translated
    yield 'matched', matched
    yield 'expanded', expanded


def check(plan, marks):
    if len(plan['strokes']) != 999 or len(marks) != 4:
        raise ValueError('expected third round')
    for a,b in zip(plan['strokes'][FOUR], marks):
        if dict(a, points=b['points'], pressure=b['pressure']) != b:
            raise ValueError('brush changed')
        xy = np.asarray(b['points'])
        if not ((xy > [355, 545]).all() and (xy < [615, 735]).all()):
            raise ValueError('centreline outside study')
        pressure = b['pressure']
        if not (0 < min(pressure) <= max(pressure) <= 1 and
                abs(force_mean(xy, pressure)-.4) < .00001):
            raise ValueError('pressure check failed')
    return dict(plan, strokes=plan['strokes'][:FOUR.start]+marks+plan['strokes'][FOUR.stop:])


def assess(root, out, rows):
    ref = gray((root/'manet.jpg').read_bytes())[712:1912, 70:1750]
    baseline = cv2.imread(str(out/'000.png'))
    outside = np.ones(ref.shape, bool)
    outside[PATCH] = False
    def smooth(a):
        return cv2.GaussianBlur(a, (0,0), 4)[PATCH]
    target = smooth(ref)
    def bands(a):
        # Final horizontal slice of the right tuft vs its centre, 90 px wide.
        return [round(float(a[y:y+28, 500:590].mean()), 3) for y in (624, 674)]
    for name, row in rows.items():
        path = out/(name+'.png')
        img = gray(path.read_bytes())
        if not np.array_equal(cv2.imread(str(path))[outside], baseline[outside]):
            raise ValueError('outside patch changed')
        d = abs(smooth(img)-target)
        row.update(mae=round(float(d.mean()), 4), left=round(float(d[:, :125].mean()), 4),
                   right=round(float(d[:, 125:].mean()), 4), bands=bands(img),
                   gray=round(float(img[PATCH].mean()), 3))
        print(name, row, flush=True)
    write(out/'metrics.json', dict(reference=bands(ref), variants=rows))


def main(binary, root, out):
    plan = json.loads((root/'contact-final/combined.json').read_text(encoding='utf8'))
    out.mkdir(parents=True, exist_ok=False)
    rows, paths = {}, {}
    for name, marks in variants(plan['strokes'][FOUR]):
        doc = check(plan, marks)
        png = proof(binary, doc)
        if name == '000' and png != (root/'contact-final/combined.png').read_bytes():
            raise RuntimeError('round 3 changed')
        (out/(name+'.png')).write_bytes(png)
        paths[name] = marks
        rows[name] = distances(marks)
    write(out/'paths.json', paths)
    assess(root, out, rows)
    template = Path(__file__).with_suffix('.html').read_text(encoding='utf8')
    html = template.replace('__STATS__', (out/'metrics.json').read_text(encoding='utf8'))
    (out/'index.html').write_text(html.replace('__PATHS__', (out/'paths.json').read_text(
        encoding='utf8')), encoding='utf8')
    for name in ('110', min(rows, key=lambda key: rows[key]['mae'])):
        if (out/name).exists():
            continue
        doc = check(plan, paths[name])
        write(out/(name+'.json'), doc)
        if replay(binary, doc, out/name) != (out/(name+'.png')).read_bytes():
            raise RuntimeError('replay mismatch')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ('binary', 'root', 'out'):
        parser.add_argument(arg, type=Path)
    main(**vars(parser.parse_args()))
