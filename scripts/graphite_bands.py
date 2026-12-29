"""Plan fixed-load graphite hatching along hand-authored guide curves.

Input lines are x,y pairs. Each band starts with weight and half-spread in
canvas units, followed by x,y pairs. No reference pixels enter this planner.
Run with 'python scripts/graphite_bands.py guide.json new-plan.json'.
"""
import argparse
import json
import math
import random
from pathlib import Path

from graphite_fixed import check


def curve(coords, offset):
    if len(coords) < 4 or len(coords) % 2:
        raise ValueError('need at least two x,y pairs')
    points = [(x-offset[0], y-offset[1]) for x, y in zip(coords[::2], coords[1::2])]
    # Round the bends in the control polygon while keeping both endpoints.
    for _ in range(2):
        rounded = [points[0]]
        for a, b in zip(points, points[1:]):
            for t in (.23, .77):
                rounded.append(tuple(u + t*(v-u) for u, v in zip(a, b)))
        points = rounded + [points[-1]]
    return points


def hatch(path, spread, position, rng):
    # One continuous sweep. Vary the reach and bow of the whole pencil mark.
    start, end = path[0], path[-1]
    length = math.dist(start, end)
    if not length:
        raise ValueError('open bands only')
    dx, dy = ((b-a)/length for a, b in zip(start, end))
    extension = rng.uniform(-.16, .08)
    shift = rng.uniform(-.09, .09)
    tilt = rng.uniform(-.48, .48)
    bow = rng.uniform(-.25, .25)
    points = []
    for i, (x, y) in enumerate(path):
        t = i/(len(path)-1) - .5
        along = length * (shift + t * extension * 2)
        across = spread * (position + tilt*t + bow*math.cos(math.pi*t))
        points.append((x + dx*along - dy*across, y + dy*along + dx*across))
    return points


def plan(guide, budget=600, seed=762, priority=True, pool=1200):
    rng = random.Random(seed)
    offset = guide.get('offset', [0, 0])
    strokes = []
    groups = {}
    canvas = guide['canvas']
    width = .3 / min(198/canvas['width'], 148/canvas['height'])

    def add(name, points):
        groups.setdefault(name, len(strokes))
        strokes.append(dict(brush='graphite', grade='6b', tip='fine', paper='sketch',
                            width=round(width, 5), color='#241B18', opacity=1,
                            pressure=[.9]*len(points), grain=.45, hand=0,
                            points=[[round(x, 3), round(y, 3)] for x, y in points]))

    for name, paths in guide['lines'].items():
        for coords in paths:
            add(name, curve(coords, offset))
    count = len(strokes)
    if not count <= budget <= pool:
        raise ValueError('budget must cover guides and cannot exceed pool size')
    weight = sum(b[0] for group in guide['bands'].values() for b in group)
    if weight <= 0 or set(groups).intersection(guide['bands']):
        raise ValueError('use weighted bands and distinct group names')
    total = 0
    for name, bands in guide['bands'].items():
        for w, spread, *coords in bands:
            if w <= 0 or spread <= 0:
                raise ValueError('positive weight and spread required')
            total += w
            n = count + round(total*(pool-count)/weight) - len(strokes)
            base = curve(coords, offset)
            for j in range(n):
                u = 2*(j + rng.random())/n - 1
                add(name, hatch(base, spread, u, rng))

    # Both versions draw from the same shuffled list, in the same drawing order.
    order = list(range(pool))
    rng.shuffle(order)
    if priority:
        order = list(range(count)) + [i for i in order if i >= count]
    take = sorted(order[:budget])
    starts = list(groups.items())
    selected = {}
    for (name, lo), hi in zip(starts, [v for _, v in starts[1:]]+[pool]):
        if any(lo <= i < hi for i in take):
            selected[name] = sum(i < lo for i in take)
    result = dict(canvas=canvas, groups=selected, strokes=[strokes[i] for i in take])
    report, motion = check(result, inset=1)
    if motion is None:
        raise ValueError(report)
    return result


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('guide', type=Path)
    parser.add_argument('output', type=Path)
    parser.add_argument('--seed', type=int, default=762)
    parser.add_argument('--budget', type=int, default=600)
    parser.add_argument('--uniform', action='store_true')
    args = parser.parse_args()
    result = plan(json.loads(args.guide.read_text(encoding='utf-8-sig')),
                  args.budget, args.seed, not args.uniform)
    with args.output.open('x', encoding='utf8') as out:
        json.dump(result, out, separators=(',', ':'))
