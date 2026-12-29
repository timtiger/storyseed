"""Controlled digital graphite contact study for Manet. No scan is used to plan strokes.

python scripts/manet_contact.py zzbuild/release/storyseed.exe output/masters/manet NEW_DIR
"""
import argparse
import itertools
import json
from pathlib import Path

import cv2
import numpy as np

from graphite_study import proof, replay
from manet_returns import gray, ribbon, SAMPLES

# Sheet height x width in the Met record, using the uncropped scan.
MM = (108 / 1996 + 117 / 2158) / 2
AREAS = {'belly': (355, 545, 615, 735), 'back': (280, 110, 710, 280)}
# Independent back guides, perpendicular to the belly tufts. Kept fixed for every run.
BACK = [
    [(166, 493), (175, 324), (183, 496), (200, 341), (202, 519), (213, 366)],
    [(166, 629), (179, 435), (187, 648), (199, 416), (207, 662), (223, 426), (227, 634)],
    [(163, 467), (173, 343), (184, 487), (193, 312), (205, 491), (216, 337), (223, 432)],
    [(159, 616), (172, 493), (185, 643), (198, 422), (207, 616), (220, 442), (233, 656)],
]
CUT = slice(295, 324)
BELLY = slice(493, 497)


def write(path, data):
    path.write_text(json.dumps(data, ensure_ascii=False, allow_nan=False,
                               separators=(',', ':')), encoding='utf8')


def force_mean(points, pressures):
    ds = np.linalg.norm(np.diff(points, axis=0), axis=1)
    p = np.array(pressures)
    return np.average((p[1:]+p[:-1])/2, weights=ds)


def back_paths(templates):
    marks = []
    for guide, brush in zip(BACK, templates):
        raw, pressure = ribbon(guide, 'pressure')
        # Bow the sweeps along the spine. No change to their lateral spacing.
        points = [[x, round(y+0.00075*(x-465)**2, 3)] for y, x in raw]
        mean = force_mean(points, pressure)
        marks.append(dict(brush, points=points, pressure=[round(p*.4/mean, 5) for p in pressure]))
    return marks


def contact(marks, base, finish, light):
    result = []
    for index, stroke in enumerate(marks):
        mode = base if index < 2 else finish
        load = stroke['pressure'] if light else [.4]*len(stroke['points'])
        result.append(dict(stroke, tip=mode, pressure=load))
    return result


def compose(plan, back, belly):
    strokes = plan['strokes']
    groups = {key: value + (len(back)-29 if value >= CUT.stop else 0)
              + (len(belly)-4 if value >= BELLY.stop else 0)
              for key, value in plan['groups'].items()}
    return dict(plan, groups=groups, strokes=strokes[:CUT.start]+back+
                strokes[CUT.stop:BELLY.start]+belly+strokes[BELLY.stop:])


def swatches(binary, out, canvas, template):
    # Three true paths per cell, offset on the paper, measured away from the ends.
    rows = list(itertools.product((6, 12, 29), (.2, .4, .6), ('fine', 'side')))
    marks = []
    for i, (width, p, tip) in enumerate(rows):
        for x in (32, 300, 568):
            y = i*56+29
            marks.append(dict(template, hand=0, width=width, tip=tip, pressure=[p, p],
                              opacity=.6, points=[[x, y], [x+226, y]]))
    plan = dict(canvas=dict(canvas, width=828, height=56*len(rows)), strokes=marks)
    write(out/'swatches.json', plan)
    png = proof(binary, plan)
    (out/'swatches.png').write_bytes(png)
    img = gray(png)
    paper = img[0, 0]
    stats = []
    for i, (width, p, tip) in enumerate(rows):
        y = i*56+29
        profiles = [np.maximum(0, paper-img[y-26:y+27, x:x+180]).mean(axis=1)
                    for x in (55, 323, 591)]
        if any(q.sum() <= 0 for q in profiles):
            raise ValueError('blank test strip')
        # Effective width of a rectangle with the same area and peak darkness.
        widths = [q.sum()/q.max()*MM for q in profiles]
        stats.append(dict(width=width, nominal_mm=round(width*MM, 3), load=p, tip=tip,
                          effective_mm=round(float(np.mean(widths)), 3),
                          peak=round(float(np.mean([q.max() for q in profiles])), 2),
                          total=round(float(np.mean([q.sum() for q in profiles])), 2)))
    write(out/'calibration.json', stats)


def turn_mask(marks, rect):
    x, y, X, Y = rect
    yy, xx = np.mgrid[y:Y, x:X]
    region = np.zeros_like(xx, dtype=bool)
    for mark in marks[2:]:
        for a, b in mark['points'][SAMPLES:-1:SAMPLES]:
            region |= (xx-a)**2 + (yy-b)**2 <= 64
    return region


def evaluate(root, out, variants, paths):
    full = gray((root/'manet.jpg').read_bytes())
    if full.shape != (2158, 1996):
        raise ValueError('expected the full uncropped scan')
    ref = full[712:1912, 70:1750]
    blank = gray((out/'blank.png').read_bytes())
    prior = cv2.imdecode(np.frombuffer((out/'prior.png').read_bytes(), np.uint8), 1)
    outside = np.ones(ref.shape, dtype=bool)
    masks = {}
    for area, (x, y, X, Y) in AREAS.items():
        outside[y:Y, x:X] = False
        masks[area] = turn_mask(paths[area], AREAS[area])
    rows = {}
    # Match the previous study: blur before cropping, to avoid reflected edges.
    goal = cv2.GaussianBlur(ref, (0, 0), 4)
    for name in variants:
        data = (out/(name+'.png')).read_bytes()
        rgb = cv2.imdecode(np.frombuffer(data, np.uint8), 1)
        if np.any(rgb[outside] != prior[outside]):
            raise ValueError('unexpected change outside test areas: '+name)
        image = gray(data)
        rows[name] = {}
        difference = cv2.GaussianBlur(image, (0, 0), 4) - goal
        for area, (x, y, X, Y) in AREAS.items():
            a, b = image[y:Y, x:X], ref[y:Y, x:X]
            dark = (blank[y:Y, x:X]-a)[masks[area]]
            err = difference[y:Y, x:X]
            rows[name][area] = dict(mae=round(float(abs(err).mean()), 4),
                                    turn=round(float(dark.mean()), 3),
                                    gray=round(float(a.mean()), 3),
                                    target=round(float(b.mean()), 3))
    write(out/'metrics.json', rows)
    return rows


def combine(binary, out):
    """Keep the light turns and check that the two independent edits compose exactly."""
    doc = json.loads((out/'mixed.json').read_text(encoding='utf8'))
    for s in doc['strokes'][CUT]:
        s['tip'] = 'side'
    write(out/'combined.json', doc)
    png = proof(binary, doc)
    saved = json.loads((out/'combined.json').read_text(encoding='utf8'))
    if png != replay(binary, saved, out/'combined'):
        raise RuntimeError('combined replay changed')
    (out/'combined.png').write_bytes(png)
    actual = cv2.imdecode(np.frombuffer(png, np.uint8), 1)
    expected = cv2.imdecode(np.frombuffer((out/'mixed.png').read_bytes(), np.uint8), 1)
    other = cv2.imdecode(np.frombuffer((out/'back-side.png').read_bytes(), np.uint8), 1)
    x, y, X, Y = AREAS['back']
    if not np.array_equal(other[y:Y, x:X], actual[y:Y, x:X]):
        raise RuntimeError('back control differs')
    mask = np.ones(expected.shape[:2], dtype=bool)
    mask[y:Y, x:X] = False
    if not np.array_equal(actual[mask], expected[mask]):
        raise RuntimeError('changes outside back area')
    stats = json.loads((out/'metrics.json').read_text(encoding='utf8'))
    stats['combined'] = dict(belly=stats['mixed']['belly'], back=stats['back-side']['back'])
    write(out/'metrics.json', stats)


def study(binary, root, out):
    prior = json.loads((root/'continuous/layered.json').read_text(encoding='utf8'))
    if len(prior['strokes']) != 999 or prior['groups']['belly'] != BELLY.start:
        raise ValueError('expected four-stroke belly control')
    out.mkdir(parents=True, exist_ok=False)
    belly = prior['strokes'][BELLY]
    back = back_paths(belly)
    swatches(binary, out, prior['canvas'], belly[0])
    variants = {'prior': prior, 'blank': compose(prior, [], [])}
    for a, b, light in itertools.product(('fine', 'side'), ('fine', 'side'), (False, True)):
        key = a[0]+b[0]+('-ease' if light else '-steady')
        variants[key] = compose(prior, contact(back, a, b, light), contact(belly, a, b, light))
    candidates = list(variants)[2:]
    # Secondary controls: toggle the contact on the old 29 back strokes in isolation.
    old = prior['strokes'][CUT]
    variants['back-side'] = compose(prior, [dict(s, tip='side') for s in old], belly)
    variants['mixed'] = compose(prior, old, contact(belly, 'side', 'fine', True))
    for name, doc in variants.items():
        png = proof(binary, doc)
        if name == 'prior' and png != (root/'continuous/layered.png').read_bytes():
            raise RuntimeError('the previous drawing no longer reproduces')
        (out/(name+'.png')).write_bytes(png)
        print('drawn', name, flush=True)
    scores = evaluate(root, out, variants, dict(belly=belly, back=back))
    selected = min(candidates, key=lambda k: scores[k]['belly']['mae'])
    print('selected on belly only', selected, scores[selected], flush=True)
    write(out/'study.json', dict(selected=selected, boxes=AREAS, mm_per_pixel=MM,
                               back=back, belly=belly))
    for key in sorted({selected, 'sf-ease', 'mixed'}):
        write(out/(key+'.json'), variants[key])
        if replay(binary, variants[key], out/key) != (out/(key+'.png')).read_bytes():
            raise RuntimeError('saved project mismatch')
    combine(binary, out)
    print('verified', flush=True)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ('binary', 'root', 'out'):
        parser.add_argument(arg, type=Path)
    args = parser.parse_args()
    study(args.binary, args.root, args.out)
