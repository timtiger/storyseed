"""Rebalance the graphite already on the page. Never add marks or change geometry."""
import cv2 as cv
import numpy as np

from graphite_paths import blur, contours, density


def loss(target, rendered):
    """Compare darkness at three scales, including the negative space."""
    err = rendered - target
    mid = blur(err, 2)
    return float(.20*np.abs(err).mean() + .40*np.abs(mid).mean() +
                 .20*np.abs(blur(mid, 6)).mean() + .20*np.abs(blur(err, .65)-mid).mean())


def rebalance(strokes, target, actual, power=1.2, local=1.25):
    """Estimate missing graphite at each control point of overlapping strokes.

    Sample on a footprint proportional to nib size. A stabilizer caps the
    effect of nearly blank paper. Pressure may vary along an existing stroke,
    but never beyond the engine's range. Preserve endpoints' original taper.
    """
    if not strokes:
        return []
    sizes = np.array([len(s['points']) for s in strokes])
    offsets = np.cumsum(sizes) - sizes
    xy = np.concatenate([np.asarray(s['points'], dtype=np.float32) for s in strokes])
    widths = np.repeat([s['width'] for s in strokes], sizes)
    if not np.isfinite(xy).all():
        raise ValueError('expected finite coordinates')
    x, y = np.rint(xy).astype(np.int32).T
    x = x.clip(0, target.shape[1] - 1)
    y = y.clip(0, target.shape[0] - 1)
    scales = np.digitize(widths, [3.2, 6.5, 12.5])
    adjustments = np.zeros(len(x), dtype=np.float32)
    for band, sigma in enumerate((.85, 1.6, 2.8, 4.8)):
        use = scales == band
        if not use.any():
            continue
        at = y[use], x[use]
        desired = blur(target, sigma)[at]
        seen = blur(actual, sigma)[at]
        adjustments[use] = np.log((desired + .03)/(seen + .03))
    adjustments = np.clip(adjustments*power, -.68, .76)
    means = np.add.reduceat(adjustments, offsets) / sizes
    # A rolling mean combines neighbours only within a single path.
    start = np.repeat(offsets, sizes)
    end = start + np.repeat(sizes, sizes) - 1
    idx = np.arange(len(x))
    smoothed = (.5*adjustments + .25*adjustments[np.maximum(start, idx-1)] +
                .25*adjustments[np.minimum(end, idx+1)])
    old_alpha = np.array([s['opacity'] for s in strokes])
    alpha = np.clip(old_alpha*np.exp(means), .001, 1.)
    global_gain = np.repeat(np.log(alpha/np.maximum(.001, old_alpha)), sizes)
    p = np.concatenate([np.asarray(s['pressure']) for s in strokes])
    pressure = np.clip(p*np.exp(local*(smoothed - global_gain)), .01, 1.)
    return [dict(s, opacity=round(float(a), 4), pressure=pressure[i:i+n].round(4).tolist())
            for s, a, i, n in zip(strokes, alpha, offsets, sizes)]


def coverage(gray, paper):
    """Average darkness across the nib in brightness space, before taking ratios.

    Averaging log densities gives a few black lines disproportionate weight
    over their white gaps. Use the same dark floor as the path planner.
    """
    return 1. - np.exp(-density(gray, paper))


def refine(doc, png, gray, paper, rounds, render, checkpoint=None, power=1.2, local=1.25, *, optical=False):
    """Accept a pass only after an actual StorySeed replay reduces discrepancy."""
    def pixels(png):
        return cv.imdecode(np.frombuffer(png, np.uint8), cv.IMREAD_GRAYSCALE).astype(np.float32)

    signal = density if optical else coverage
    target = signal(gray, paper)
    clipped = gray.astype(np.float32).clip(max=paper)
    actual = pixels(png)
    best = loss(clipped, actual)
    log = [dict(step=0, loss=best, accepted=True)]
    for i in range(rounds):
        strokes = rebalance(doc['strokes'], target, signal(actual, paper), power, local)
        candidate = dict(doc, strokes=strokes)
        trial = render(candidate)
        seen = pixels(trial)
        cost = loss(clipped, seen)
        log.append(dict(step=i+1, loss=cost, accepted=cost < best))
        if cost >= best:
            break
        doc, png, actual, best = candidate, trial, seen, cost
        if checkpoint:
            checkpoint('pass%02d' % (i+1), doc, png)
    return doc, png, log


def touch_up(doc, png, gray, paper, extra, render, settings, checkpoint=None):
    """Add short contour strokes only where directional marks are missing.

    Existing strokes are immutable. If a candidate darkens the wrong areas,
    try half the opacity, then discard it. Never score the estimated footprint.
    """
    if not 0 <= extra <= 100000 - len(doc['strokes']):
        raise ValueError('the combined budget cannot exceed 100000 strokes')
    target = gray.astype(np.float32).clip(max=paper)
    desired = density(target, paper)
    actual = cv.imdecode(np.frombuffer(png, np.uint8), 0).astype(np.float32)
    best = loss(target, actual)
    log = []
    initial = len(doc['strokes'])
    for step, (sigma, share) in enumerate(((1.45, .25), (1.05, .60), (.75, 1.)), 1):
        limit = round(extra * share) - (len(doc['strokes']) - initial)
        if limit <= 0:
            continue
        # Ignore broad underpainting: narrowing a missing contour must not
        # fill the light gap between two neighbouring strokes.
        error = desired - density(actual, paper)
        local = np.maximum(0, error - .7*blur(error, 3*sigma))
        available = np.maximum(0, np.minimum(error, local))
        marks = contours(blur(desired, .5), available, sigma, limit, settings)
        if not marks:
            continue
        name = 'extra%06d' % len(doc['strokes'])
        for scale in (1., .5):
            batch = [dict(s, opacity=max(.001, round(scale*s['opacity'], 4))) for s in marks]
            candidate = dict(doc, strokes=doc['strokes'] + batch,
                             groups={**doc.get('groups', {}), name: len(doc['strokes'])})
            trial = render(candidate)
            seen = cv.imdecode(np.frombuffer(trial, np.uint8), 0).astype(np.float32)
            cost = loss(target, seen)
            log.append(dict(step=step, count=len(batch), scale=scale, before=best, loss=cost, accepted=cost < best))
            if cost < best:
                doc, png, actual, best = candidate, trial, seen, cost
                if checkpoint:
                    checkpoint(name, doc, png)
                break
    return doc, png, log
