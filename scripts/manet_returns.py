"""Replay the Manet belly with four continuous graphite techniques and two controls.

python scripts/manet_returns.py zzbuild/release/storyseed.exe output/masters/manet NEW_OUTPUT
The scan is used only after rendering, for measurement. The input plan remains untouched.
"""
import argparse
import json
import math
from pathlib import Path

import cv2
import numpy as np
from graphite_study import proof, replay

# Consecutive upper and lower turning points, measured in study coordinates.
# Two distinct tufts leave an open strip between them.
GUIDES = [
    [(384, 668), (421, 583), (407, 678), (442, 572), (423, 663),
     (462, 589), (450, 689), (475, 565), (468, 661)],
    [(478, 683), (515, 577), (505, 699), (528, 600), (526, 678),
     (545, 570), (544, 713), (563, 607), (564, 688), (579, 577),
     (586, 709), (595, 616)],
]
START, STOP = 493, 512
SAMPLES = 20
MODES = ('original', 'split', 'fold', 'wave', 'loop', 'pressure')
TONES = {'medium': .44, 'deep': .66}


def ribbon(guide, mode):
    """Use the same extrema for every path. Vary bow and time spent near the bend."""
    points, force = [], []
    for i, ((x, y), (u, v)) in enumerate(zip(guide, guide[1:])):
        for j in range(SAMPLES):
            t = j / SAMPLES
            # Smoothed triangle vs sinusoid. At a turn dY/dt is zero.
            ease = .5 - .5 * math.cos(math.pi*t)
            if mode in ('wave', 'loop'):
                f = ease
            else:
                r = .13
                if t < r:
                    f = t*t / (2*r*(1-r))
                elif t > 1-r:
                    f = 1 - (1-t)**2 / (2*r*(1-r))
                else:
                    f = (t-r/2) / (1-r)
            # Same lateral tangent on both sides. Reverse it at alternate loop tips.
            span = (-1)**i * 13 if mode == 'loop' else 5
            sway = (math.sin(math.pi*t) if mode == 'loop' else .5*math.sin(math.tau*t))
            points.append([round(x+(u-x)*f+span*sway, 3), round(y+(v-y)*f, 3)])
            force.append(.10 + .47*math.sin(math.pi*t)**2 if mode == 'pressure' else .40)
    points.append(list(guide[-1]))
    force.append(force[0])
    # Match mean simulated pressure by distance, not by sample count.
    length = np.linalg.norm(np.diff(points, axis=0), axis=1)
    scale = .4 / np.average((np.array(force[1:])+force[:-1])/2, weights=length)
    return points, [round(p*scale, 5) for p in force]


def strokes_for(mode):
    if mode not in MODES[1:]:
        raise ValueError(mode)
    result = []
    for guide in GUIDES:
        points, pressure = ribbon(guide, mode)
        step = SAMPLES if mode == 'split' else len(points)-1
        for start in range(0, len(points)-1, step):
            section = slice(start, start+step+1)
            result.append(dict(brush='graphite', grade='6b', tip='fine', paper='sketch',
                               color='#241B18', width=12, hand=0, grain=.8, opacity=.22,
                               points=points[section], pressure=pressure[section]))
    return result


def replace(plan, marks):
    if len(plan['strokes']) != 1014 or plan['groups']['belly'] != START:
        raise ValueError('expected the original Manet pencilC plan')
    shift = len(marks) - (STOP-START)
    groups = {k: i+shift if i >= STOP else i for k, i in plan['groups'].items()}
    return dict(plan, groups=groups, strokes=plan['strokes'][:START]+marks+plan['strokes'][STOP:])


def distances(marks):
    paths = [s['points'] for s in marks]
    draw = sum(math.dist(a, b) for p in paths for a, b in zip(p, p[1:]))
    travel = sum(math.dist(p[-1], q[0]) for p, q in zip(paths, paths[1:]))
    return dict(strokes=len(paths), lifts_between=len(paths)-1,
                down_px=round(draw, 2), up_px=round(travel, 2))


def gray(data):
    return cv2.imdecode(np.frombuffer(data, dtype=np.uint8), 0).astype(float)


def evaluate(root, out, results):
    ref = gray((root/'manet.jpg').read_bytes())[712:1912, 70:1750]
    base = gray((out/'blank.png').read_bytes())
    original = gray((out/'original.png').read_bytes())
    yy, xx = np.indices(base.shape)
    patch = (xx >= 355) & (xx < 615) & (yy >= 545) & (yy < 735)
    outside = ~patch
    tips = np.zeros_like(patch)
    for guide in GUIDES:
        for x, y in guide[1:-1]:
            tips |= (xx-x)**2+(yy-y)**2 <= 8**2
    def blur(image):
        return cv2.GaussianBlur(image, (0, 0), 4)[patch]
    goal = blur(ref)
    for name, row in results.items():
        img = gray((out/(name+'.png')).read_bytes())
        delta = base-img
        row.update(tip_mean=round(float(delta[tips].mean()), 3),
                   tip_p95=round(float(np.percentile(delta[tips], 95)), 3),
                   mean_gray=round(float(img[patch].mean()), 3),
                   blank_pct=round(100*float((img[patch] >= 213).mean()), 3),
                   blur_mae=round(float(abs(blur(img)-goal).mean()), 3),
                   changed_outside=int(np.count_nonzero(img[outside]!=original[outside])))
        print(name, row, flush=True)
    results['reference'] = dict(mean_gray=round(float(ref[patch].mean()), 3),
                                blank_pct=round(100*float((ref[patch] >= 213).mean()), 3))
    (out/'results.json').write_text(json.dumps(results, indent=2), encoding='utf8')


def layered_marks():
    """Loose side-of-pencil shading under lighter, more sharply focused turns."""
    broad = [
        [(382, 675), (413, 591), (395, 657), (450, 582), (433, 669),
         (467, 601), (442, 673), (462, 625)],
        [(503, 675), (522, 585), (530, 689), (566, 581), (540, 683),
         (568, 625), (578, 692), (575, 599), (597, 661)],
    ]
    result = []
    for guide, stroke in zip(broad, strokes_for('pressure')):
        points, pressure = ribbon(guide, 'pressure')
        result.append(dict(stroke, points=points, pressure=pressure,
                           width=29, hand=.38, opacity=.16))
    return result + [dict(s, hand=.35, opacity=.29) for s in strokes_for('pressure')]


def run(binary, root, out):
    plan = json.loads((root/'pencilC/plan.json').read_text(encoding='utf8'))
    out.mkdir(parents=True, exist_ok=False)
    variants = {'original': plan['strokes'][START:STOP]}
    variants.update({mode: strokes_for(mode) for mode in MODES[1:]})
    # Separate contrast trials from the matched comparison.
    for mode, blend in TONES.items():
        variants[mode] = [dict(s, opacity=blend) for s in variants['pressure']]
    variants.update(layered=layered_marks(), blank=[])
    results = {}
    for mode, marks in variants.items():
        doc = replace(plan, marks)
        png = proof(binary, doc)
        (out/(mode+'.png')).write_bytes(png)
        if mode == 'original' and png != (root/'pencilC/Study/exports/study.png').read_bytes():
            raise RuntimeError('cannot reproduce baseline')
        if mode == 'blank':
            continue
        results[mode] = distances(marks)
        path = out/(mode+'.json')
        path.write_text(json.dumps(doc, separators=(',', ':')), encoding='utf8')
        if mode in ('fold', 'pressure', 'medium', 'deep', 'layered'):
            saved = json.loads(path.read_text(encoding='utf8'))
            if replay(binary, saved, out/mode) != png:
                raise RuntimeError('independent replay differs: '+mode)
        print('verified', mode, flush=True)
    evaluate(root, out, results)
    if any(row.get('changed_outside') for row in results.values()):
        raise RuntimeError('changes outside test area')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ('binary', 'root', 'out'):
        parser.add_argument(arg, type=Path)
    args = parser.parse_args()
    run(args.binary, args.root, args.out)
