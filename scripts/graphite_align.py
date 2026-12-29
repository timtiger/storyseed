"""Optional local path corrections, measured on the original unwarped reference."""
import cv2 as cv
import numpy as np

from graphite_paths import blur
from graphite_refine import coverage, loss, rebalance


def coordinates(strokes):
    return np.concatenate([np.asarray(s['points'], np.float32) for s in strokes])


def with_points(stroke, points):
    # Rounding or clipping can collapse a tiny segment. Keep that stroke's
    # previous path instead of dropping a point and shifting its pressure.
    if any(a == b for a, b in zip(points, points[1:])):
        return stroke
    return dict(stroke, points=points)


def move_points(strokes, target, actual, anchor):
    """One damped brightness-constancy step. No registration of the reference.

    A small displacement d changes the ink at x from I(x) to I(x - d).
    Project the local brightness error onto the gradient. Average before
    division to favour coherent edges over individual paper grains.
    """
    if not strokes:
        return []
    height, width = target.shape
    pts = coordinates(strokes)
    counts = np.array([len(s['points']) for s in strokes])
    sizes = np.repeat([s['width'] for s in strokes], counts)
    x, y = pts.T
    ix = np.clip(x.astype(np.int32), 0, width-2)
    iy = np.clip(y.astype(np.int32), 0, height-2)
    fx, fy = np.clip(x-ix, 0, 1), np.clip(y-iy, 0, 1)

    def sample(field):
        top = (1-fx)*field[iy, ix] + fx*field[iy, ix+1]
        bottom = (1-fx)*field[iy+1, ix] + fx*field[iy+1, ix+1]
        return (1-fy)*top + fy*bottom

    ink = blur(actual, 1.)
    error = ink - blur(target, 1.)
    dx = cv.Sobel(ink, cv.CV_32F, 1, 0, scale=.125)
    dy = cv.Sobel(ink, cv.CV_32F, 0, 1, scale=.125)
    denominator = blur(dx*dx + dy*dy, 1.7) + 16.
    delta = np.column_stack([sample(blur(g*error, 1.7)/denominator) for g in (dx, dy)])
    delta *= 1.55
    delta /= np.maximum(1., np.linalg.norm(delta, axis=1)/.85)[:, None]
    delta *= np.clip(5./sizes, .25, 1.)[:, None]

    # Do not smooth a stroke across a pen lift.
    offsets = np.cumsum(counts) - counts
    left = np.repeat(offsets, counts)
    right = left + np.repeat(counts, counts) - 1
    idx = np.arange(len(pts))
    moved = pts + .5*delta + .25*(delta[np.maximum(left, idx-1)] + delta[np.minimum(right, idx+1)])
    # Leave headroom for rounding both coordinates to 0.01 px.
    d = moved - anchor
    moved = anchor + d/np.maximum(1., np.linalg.norm(d, axis=1)/1.99)[:, None]
    moved = np.clip(moved, 0, [width-.01, height-.01]).round(2)
    return [with_points(s, moved[i:i+n].tolist()) for s, i, n in zip(strokes, offsets, counts)]


def align(doc, png, gray, paper, rounds, render, checkpoint=None):
    """Opt-in spatial refinement. Keep the original point count, stroke order and canvas."""
    if not doc['strokes'] or rounds == 0:
        return doc, png, []
    anchor = coordinates(doc['strokes'])
    target = gray.astype(np.float32).clip(max=paper)
    # A small mid-frequency boost compensates for nib softness on pale lines.
    band = blur(target, 1.35) - blur(target, 4.)
    band *= np.minimum(1., 18./(blur(np.abs(band), 4.) + .01))
    goal = coverage((target + .2*band).clip(0, paper), paper)

    def pixels(data):
        return cv.imdecode(np.frombuffer(data, np.uint8), 0).astype(np.float32)

    actual = pixels(png)
    best = loss(target, actual)
    history = []
    for step in range(1, rounds+1):
        paths = move_points(doc['strokes'], target, actual, anchor)
        marks = rebalance(paths, goal, coverage(actual, paper))
        trial = dict(doc, strokes=marks)
        data = render(trial)
        seen = pixels(data)
        # Score against the untouched target, never the boosted proposal.
        cost = loss(target, seen)
        distance = np.linalg.norm(coordinates(marks) - anchor, axis=1)
        history.append(dict(step=step, before=best, loss=cost, accepted=cost < best,
                            mean_px=round(float(distance.mean()), 4), max_px=round(float(distance.max()), 4)))
        if cost >= best:
            break
        doc, png, actual, best = trial, data, seen, cost
        if checkpoint:
            checkpoint('align%02d' % step, doc, png)
    return doc, png, history
