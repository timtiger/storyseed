"""An analytic still-life target. Geometry and lighting are separate from pencil marks."""
import cv2 as cv
import numpy as np


PAPER = 242
# Half-width, half-height, darkest pigment and diffuse range in gray levels.
FRUIT = {'pear': (164, 234, 96, 138), 'apple': (171, 157, 72, 146), 'plum': (108, 105, 51, 114)}


def layout(fruits):
    """Place left to right, bringing the central fruit forward."""
    radii = [FRUIT[f][0] for f in fruits]
    scale = min(1.23, 840 / (1.84 * sum(radii)))
    scale = min(scale, 257 / max(FRUIT[f][1] for f in fruits))
    cursor = 600 - .92 * sum(radii) * scale
    objects = []
    for i, (name, radius) in enumerate(zip(fruits, radii)):
        front = i == len(fruits)//2
        x = cursor + .92 * radius * scale
        cursor += 1.84 * radius * scale
        base = 674 + (42 if front and len(fruits) > 1 else -12*i)
        objects.append((base, x, name, scale, [-.105, .085, -.075][i]))
    return sorted(objects)


def sprig(gray, x, y, size, lean, leaf):
    t = np.linspace(0, 1, 55)
    stem = np.stack((x + lean*size*(.38*t + .09*np.sin(np.pi*t)), y - size*t), axis=1)
    for shift, width, ink in [(0, 10, 63), (-2, 3, 157)]:
        cv.polylines(gray, [np.rint(stem + [shift, 0]).astype(np.int32)], False, ink, width, cv.LINE_AA)
    if not leaf:
        return
    a, b = stem[35]
    axis = np.stack((a+lean*size*1.35*t, b-size*(.4*np.sin(np.pi*t)+.11*t)), axis=1)
    spread = size*.28*np.sin(t*np.pi)**1.3
    for sign, ink in ((-1, 124), (1, 84)):
        rim = axis + np.stack((-.35*lean*spread, spread*sign), axis=1)
        cv.fillPoly(gray, [np.rint(np.vstack((axis, rim[::-1]))).astype(np.int32)], ink, cv.LINE_AA)
        for j in range(6, 45, 8):
            cv.line(gray, tuple(axis[j].astype(int)), tuple(rim[j+7].astype(int)), ink+36, 2, cv.LINE_AA)
    cv.polylines(gray, [axis.astype(np.int32)], False, 184, 3, cv.LINE_AA)


def scene(fruits, light, finish):
    if (not isinstance(fruits, list) or not 1 <= len(fruits) <= 3 or
            any(not isinstance(f, str) or f not in FRUIT for f in fruits)):
        raise ValueError('choose 1–3 fruits from pear, apple, plum')
    if light not in ('left', 'right') or finish not in ('line', 'shaded'):
        raise ValueError('use left or right and line or shaded')
    objects = layout(fruits)
    side = -1 if light == 'left' else 1
    y, x = np.indices((900, 1200), dtype=np.float32)
    gray = np.full(x.shape, PAPER, np.float32)
    for base, cx, name, scale, _ in objects:
        r = FRUIT[name][0]*scale
        for dx, dy, sx, sy, depth in ((-side*.82, -.04, 1.15, .205, 60), (0, -.02, .68, .085, 113)):
            d = ((x-cx-r*dx)/(r*sx))**2 + ((y-base-r*dy)/(r*sy))**2
            gray = np.minimum(gray, PAPER - depth*np.exp(-d))
    gray = np.rint(gray).astype(np.uint8)
    silhouettes = np.zeros_like(gray)
    for index, (base, cx, name, scale, tilt) in enumerate(objects, start=1):
        rx, ry, dark, diffuse = FRUIT[name]
        rx, ry = rx*scale, ry*scale
        cy = base-ry
        u = (x-cx-tilt*(y-cy))/rx
        v = (y-cy)/ry
        if name == 'pear':
            width = .95 + .22*v - .34*np.exp(-((v+.55)/.39)**2)
        elif name == 'apple':
            v = v - .112*np.exp(-(u/.21)**2 - ((v+.89)/.26)**2)
            width = 1 - .105*v
        else:
            width = 1 - .065*v
        radius = (u/width)**2 + v*v
        mask = radius <= 1
        silhouettes[mask] = 60*index
        z = rx*np.sqrt(np.maximum(0., 1-radius))
        ny, nx = np.gradient(-z)
        norm = np.sqrt(1+nx*nx+ny*ny)
        intensity = (side*.585*nx - .665*ny + .46)/norm
        value = dark + diffuse*np.clip((intensity+.18)/1.18, 0, 1)**.86
        value += 23*np.exp(-((v-.79)/.16)**2) * np.clip(-intensity*3, 0, 1)
        value += (29 if name == 'pear' else 63)*np.exp(-((u-side*.29)/.104)**2-((v+.46)/.124)**2)
        if name == 'apple':
            value -= 62*np.exp(-(u/.17)**2-((v+.91)/.106)**2)
        if name == 'plum':
            value -= 17*np.exp(-((u+.16-.27*v*v)/.054)**2)
        value -= 39*np.exp(-((1-radius)*rx/6)**2)
        gray[mask] = np.clip(value[mask], 42, PAPER).astype(np.uint8)
        if name != 'plum':
            top = base - 2*ry + (.15*ry if name == 'apple' else 7)
            sprig(gray, cx+tilt*(top-cy), top, rx*.49, 1 if tilt < 0 else -1, name == 'pear')
            sprig(silhouettes, cx+tilt*(top-cy), top, rx*.49, 1 if tilt < 0 else -1, name == 'pear')
    if finish == 'line':
        smooth = cv.GaussianBlur(gray, (0, 0), 1.5)
        edges = cv.Canny(cv.GaussianBlur(silhouettes, (0, 0), 1.), 12, 32)
        ink = cv.GaussianBlur(cv.dilate(edges, np.ones((3, 3), np.uint8)), (0, 0), .95) * .54
        shade = np.where(silhouettes > 0, .39*np.maximum(0., 137.-smooth),
                         .52*np.maximum(0., 206.-smooth))
        gray = np.rint(PAPER - np.maximum(ink, shade)).astype(np.uint8)
    return gray
