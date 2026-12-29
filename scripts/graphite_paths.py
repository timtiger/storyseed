"""Model-free pencil planning. The only drawable primitives produced here are graphite paths."""
from dataclasses import dataclass
import math

import cv2 as cv
import numpy as np


@dataclass(frozen=True)
class Settings:
    # Fixed cross-resolution preset. No subject-specific parameters.
    line_share: float = .1943
    finish_share: float = .1629
    line_gain: float = 8.3694
    shade_gain: float = .8123
    overlap: float = .8399
    margin: float = .4588
    erosion: float = .9345
    span: float = 1.2738
    crosshatch: bool = False


def blur(a, sigma):
    return cv.GaussianBlur(a, (0, 0), sigma)


def density(gray, paper):
    """Optical density relative to unmarked paper and #241B18 graphite."""
    return np.maximum(0, np.log((paper - 29.) / np.maximum(gray.astype(np.float32) - 29., 12.)))


def flow(a, scale):
    g = blur(a, scale)
    x = cv.Sobel(g, cv.CV_32F, 1, 0, scale=.125)
    y = cv.Sobel(g, cv.CV_32F, 0, 1, scale=.125)
    u, v = blur(y*y - x*x, scale*2.2), blur(-2*x*y, scale*2.2)
    coherence = cv.magnitude(u, v) / (blur(x*x + y*y, scale*2.2) + 1e-6)
    return .5 * np.arctan2(v, u), coherence


def ridges(a, sigma):
    """Major tangent and contrast of dark ridges, suppressing isotropic spots."""
    g = blur(a, sigma)
    xx, yy, xy = [cv.Sobel(g, cv.CV_32F, *d, scale=.25*sigma**2)
                  for d in [(2, 0), (0, 2), (1, 1)]]
    strength = cv.magnitude(xx - yy, 2*xy)
    peak = np.maximum((strength - xx - yy)*.5, 0)
    return .5*np.arctan2(2*xy, xx - yy), peak * np.minimum(1, strength/(peak + .001))


def trace(start, tangent, ink, step, limit, threshold, follow):
    """A direction is defined modulo pi. Extend from the seed in both directions."""
    h, w = ink.shape
    parts = []
    offsets = [(0, 1), (-.34, .77), (.34, .77)] if follow else [(0, 1)]
    for turn in (math.pi, 0):
        x, y = start
        angle = float(tangent[y, x]) + turn
        path = []
        for _ in range(limit):
            dx, dy = math.cos(angle), math.sin(angle)
            x, y = x + dx*step, y + dy*step
            if not (step*.4 + 1 < x < w - step*.4 - 2 and step*.4 + 1 < y < h - step*.4 - 2):
                break
            best = 0
            for off, cost in offsets:
                ix, iy = round(x - off*step*dy), round(y + off*step*dx)
                v = float(ink[iy, ix]) * cost
                if v > best:
                    best, bx, by, offset = v, ix, iy, off
            if best < threshold:
                break
            delta = math.remainder(float(tangent[by, bx]) - angle, math.pi)
            if abs(delta) > (.92 if follow else 1.24):
                break
            angle += delta * (.72 if follow else .44)
            x, y = x - offset*step*dy, y + offset*step*dx
            path.append((x, y))
        parts.append(path)
    return parts[0][::-1] + [start] + parts[1]


def seeds(score, cell, cutoff):
    # Stable sorting makes ties deterministic even on synthetic shapes.
    peaks = cv.dilate(score, np.ones((cell, cell), np.uint8))
    y, x = np.nonzero((score == peaks) & (score > cutoff))
    for i in np.argsort(-score[y, x], kind='stable'):
        yield int(x[i]), int(y[i])


def pencil(path, width, pressure, alpha):
    pts = np.asarray(path, dtype=float)
    pts[1:-1] = .2*pts[:-2] + .6*pts[1:-1] + .2*pts[2:]
    pressure = np.clip(pressure, .08, .99)
    pressure[[0, -1]] *= .42
    return dict(brush='graphite', grade='6b', tip='fine', paper='sketch', color='#241B18',
                width=round(float(width), 2), grain=.43, hand=.15,
                opacity=round(float(alpha), 3), pressure=pressure.round(3).tolist(),
                points=pts.round(2).tolist())


def contours(target, residual, sigma, count, cfg):
    tangent, response = ridges(target, sigma)
    available = blur(residual, sigma*.75)
    response = np.minimum(response, available*.52) / (1 + 2*blur(target, 4))
    cutoff = .006
    marks = []
    for x, y in seeds(response, round(4*sigma) | 1, cutoff):
        if response[y, x] < cutoff:
            continue
        path = trace((x, y), tangent, response, sigma*2.1, 28, cutoff*.43, True)
        if len(path) < 5:
            continue
        pts = np.rint(path).astype('int32')
        xs, ys = pts.T
        contrast = response[ys, xs]
        weight = float(contrast.mean())
        if weight < cutoff*.8:
            continue
        # Don't overprint a highlight just because the neighbouring ridge is strong.
        alpha = min(.86, weight*cfg.line_gain, float(available[ys, xs].mean())*1.55)
        pressure = .69*np.clip((contrast/weight)**.45, .35, 1.24)
        marks.append(pencil(path, sigma*2.2, pressure, alpha))
        cv.polylines(response, [pts], False, 0, max(2, round(3.8*sigma)))
        if len(marks) == count:
            break
    return sorted(marks, key=lambda s: -len(s['points']))


def reserve(ink, pts, width, load):
    # Within one pass reserve only the local footprint. The next pass will
    # discard this approximation and measure StorySeed's actual output.
    x, y, w, h = cv.boundingRect(pts)
    pad = math.ceil(width*1.6)
    left, top = max(0, x-pad), max(0, y-pad)
    tile = ink[top:y+h+pad, left:x+w+pad]
    mask = np.zeros_like(tile)
    cv.polylines(mask, [pts - np.int32([left, top])], False, 1, max(1, round(width*.68)))
    tile -= blur(mask, width*.21)*load


def hatch(target, residual, width, count, rng, cfg):
    t, coherence = flow(target, min(3.6, width*.29))
    coarse, _ = flow(target, width*.64)
    t = np.where(coherence > .23, t, coarse)
    radius = max(1, round(width*.16))
    kernel = cv.getStructuringElement(cv.MORPH_ELLIPSE, (2*radius+1,)*2)
    smooth = blur(residual, width*.19)
    ink = blur(cv.addWeighted(smooth, 1-cfg.erosion, cv.erode(smooth, kernel), cfg.erosion, 0), .14*width)
    cutoff = .021 if width > 10 else .013
    score = ink + np.minimum(ink, .24)*rng.random(ink.shape, dtype=np.float32)*.18
    marks = []
    for x, y in seeds(score, round(width*.82) | 1, cutoff):
        if ink[y, x] < cutoff:
            continue
        path = trace((x, y), t, ink, .66*width, 19, max(cutoff*.45, ink[y, x]*.24), False)
        if len(path) < 5:
            continue
        pts = np.rint(path).astype('int32')
        xs, ys = pts.T
        values = ink[ys, xs]
        val = float(values.mean())
        p = min(.88, .48 + val*.48)
        alpha = min(.64 if width > 10 else .75, val*cfg.shade_gain/(.76*p))
        size = width*rng.uniform(.87, 1.13)
        pressure = p*np.clip((values/val)**.68, .24, 1.18)
        marks.append(pencil(path, size, pressure, alpha))
        reserve(ink, pts, size, cfg.overlap*p*alpha)
        if len(marks) == count:
            break
    return marks


def passes(gray, paper, budget, rng, cfg=Settings()):
    """Yield batches and receive the actual rendered grayscale canvas via send()."""
    if cfg.crosshatch:
        yield from crossed_passes(gray, paper, budget, rng, cfg)
        return
    target = blur(density(gray.astype(np.float32) + cfg.margin, paper), .64)
    remaining = target.copy()
    middle = 1 - cfg.line_share - cfg.finish_share
    used = 0
    stages = [('lines', 1.55, cfg.line_share), ('body', 15, middle*.17),
              ('form', 9, middle*.25), ('shade', 5, middle*.32),
              ('depth', 7, middle*.26), ('details', 1.0, cfg.finish_share)]
    cumulative = 0.
    for name, size, share in stages:
        cumulative += share
        count = round(cumulative*budget) - used
        if count <= 0:
            continue
        if name in ('lines', 'details'):
            batch = contours(target, remaining, size, count, cfg)
        else:
            batch = hatch(target, remaining, size*cfg.span, count, rng, cfg)
        if not batch:
            continue
        used += len(batch)
        rendered = yield name, batch
        error = target - density(rendered, paper)
        remaining = np.maximum(0, blur(error, 1.55) if name == 'shade' else error)


def ground(error, width, count, angle, rng):
    """Long, staggered strokes share a shading pass across the whole page."""
    h, w = error.shape
    ink = blur(error, width*.21)
    radius = max(1, round(width*.24))
    kernel = cv.getStructuringElement(cv.MORPH_ELLIPSE, (2*radius+1,)*2)
    ink = cv.addWeighted(ink, .4, cv.erode(ink, kernel), .6, 0)
    a = math.radians(angle)
    tangent = np.array([math.cos(a), math.sin(a)])
    normal = np.array([-math.sin(a), math.cos(a)])
    diag = np.hypot(w, h)
    length = max(60, min(width*18, .38*diag))
    spacing = max(.14*width, w*h/(count*length*.72))
    step = width*.37
    steps = np.arange(-diag/2, diag/2+width, step)
    origin = np.array([(w-1)/2, (h-1)/2])
    lines = []
    for distance in np.arange(-diag/2, diag/2, spacing):
        waves = .14*width*np.cos(steps/length*4+rng.uniform(-.8, .8)) + rng.normal(0, .02*width, len(steps))
        coords = origin + steps[:, None]*tangent + (distance+waves[:, None])*normal
        x, y = coords.T
        pts = coords[(x >= 0) & (x < w-.05) & (y >= 0) & (y < h-.05)]
        if len(pts) < 3:
            continue
        ix, iy = np.floor(pts).astype(int).T
        z = ink[iy, ix]
        start = 0
        while start < len(pts)-2:
            size = round(length/step*rng.uniform(.84, 1.12))
            if start == 0:
                size = round(size*rng.uniform(.45, 1.))
            end = min(len(pts), start+max(4, size))
            values = z[start:end]
            norm = float(np.percentile(values, 92))
            if norm > .009:
                alpha = min(.88, norm*.9*spacing/(width*.48))
                pressure = .73*np.minimum(1.34, values/norm)
                mark = pencil(pts[start:end], width*rng.uniform(.96, 1.04), pressure, alpha)
                mark.update(grain=.2, hand=.06)
                if mark['opacity'] > 0:
                    lines.append(mark)
            if end == len(pts):
                break
            start = end-2
    if len(lines) > count:
        lines = sorted(lines, key=lambda s: -len(s['points']))[:count]
    return lines


def crossed_passes(gray, paper, budget, rng, cfg):
    """For dark, continuous-tone references. Re-measure after each direction."""
    target = blur(density(gray.astype(np.float32) + cfg.margin, paper), .64)
    remaining = target.copy()
    scale = math.sqrt(gray.size/budget)
    used = 0
    stages = [('lines', 1.55, 0, .13), ('body', 1.4, -25, .32), ('form', 1.05, 38, .53),
              ('shade', .77, -61, .78), ('depth', .58, 12, .89), ('details', 1., 0, 1.)]
    for name, width, angle, total in stages:
        count = round(total*budget) - used
        if count <= 0:
            continue
        if name in ('lines', 'details'):
            batch = contours(target, remaining, width, count, cfg)
        else:
            batch = ground(remaining, min(42., max(3., scale*width)), count, angle, rng)
        if not batch:
            continue
        used += len(batch)
        rendered = yield name, batch
        remaining = np.maximum(0, target - density(rendered, paper))
