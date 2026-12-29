"""Dry-run StorySeed graphite control polylines with one fixed-width pen.

From the repository root (Python 3.10+, standard library only):
    python scripts/graphite_fixed.py output/techniques/verified/shaded/plan.json
    python scripts/graphite_fixed.py output/techniques/verified/shaded/plan.json --inset-mm 0.15

The XY platform must support straight moves, lifting and lowering a single round
pen at one mechanically preset load. The load needs calibration on real paper.
No digital pressure, brush texture, paper, colour or opacity drives the pen.
Review the source technique separately for disguised raster printing. Passing
these geometry checks does not establish device safety or visual fidelity.
"""
import argparse
import json
import math
from pathlib import Path
import re


def number(value, name):
    if type(value) not in (int, float) or not math.isfinite(value):
        raise ValueError(f'{name} must be a finite number')
    return value


def positive(value, name):
    if number(value, name) <= 0:
        raise ValueError(f'{name} must be positive')
    return value


def check(plan, area=(200, 150), pen=0.3, inset=0):
    """Return a report and, only for clear geometry, a device-independent path."""
    w, h = (positive(v, 'area dimension') for v in area)
    radius = positive(pen, 'pen width') / 2
    if pen > min(w, h) or not 0 <= number(inset, 'inset') < min(w, h) / 2:
        raise ValueError('pen or inset does not fit in the drawing area')
    canvas = plan.get('canvas') if isinstance(plan, dict) else None
    if not isinstance(canvas, dict) or not isinstance(canvas.get('background'), str) or not re.fullmatch(
            r'#[0-9a-fA-F]{6}', canvas['background']):
        raise ValueError('expected a canvas with solid #RRGGBB paper')
    strokes = plan.get('strokes')
    if not isinstance(strokes, list) or not strokes:
        raise ValueError('expected a non-empty stroke list')
    width = positive(canvas.get('width'), 'canvas width')
    height = positive(canvas.get('height'), 'canvas height')
    scale = positive(min((w - 2 * inset) / width, (h - 2 * inset) / height), 'scale')
    dx, dy = (w - scale * width) / 2, (h - scale * height) / 2
    paths, lengths, moves = [], [], []
    overhang, short = [], []
    widths, opacities = set(), set()
    varying = 0
    clearance = min(w, h)
    for index, mark in enumerate(strokes, 1):
        label = f'stroke {index}'
        if not isinstance(mark, dict) or mark.get('brush') != 'graphite':
            raise ValueError(f'{label}: expected graphite')
        widths.add(positive(mark.get('width'), f'{label} width'))
        opacity = positive(mark.get('opacity'), f'{label} opacity')
        if opacity > 1:
            raise ValueError(f'{label}: opacity exceeds 1')
        opacities.add(opacity)
        points, pressure = mark.get('points'), mark.get('pressure')
        if not isinstance(points, list) or len(points) < 2:
            raise ValueError(f'{label}: expected at least two points')
        if not isinstance(pressure, list) or len(pressure) != len(points):
            raise ValueError(f'{label}: expected one pressure per point')
        path = []
        edge = min(w, h)
        for j, (point, force) in enumerate(zip(points, pressure), 1):
            where = f'{label} point {j}'
            if not 0 <= number(force, f'{where} pressure') <= 1:
                raise ValueError(f'{where}: pressure outside [0, 1]')
            if not isinstance(point, list) or len(point) != 2:
                raise ValueError(f'{where}: expected [x, y]')
            x, y = (number(v, where) for v in point)
            if not (0 <= x <= width and 0 <= y <= height):
                raise ValueError(f'{where}: outside source canvas')
            xy = (dx + scale * x, dy + scale * y)
            if path and path[-1] == xy:
                raise ValueError(f'{where}: zero-length segment')
            path.append(xy)
            edge = min(edge, xy[0], w - xy[0], xy[1], h - xy[1])
        varying += min(pressure) != max(pressure)
        # A straight segment stays inside the inset rectangle if both ends do.
        clearance = min(clearance, edge - radius)
        if edge < radius - 1e-9:
            overhang.append(index)
        length = math.fsum(math.dist(a, b) for a, b in zip(path, path[1:]))
        if length <= pen + 1e-9:
            short.append(index)
        lengths.append(length)
        if paths:
            moves.append(math.dist(paths[-1][-1], path[0]))
        paths.append(path)

    setup = dict(area_mm=[w, h], pen_width_mm=pen, load='fixed_uncalibrated',
                 origin='top_left', x='right', y='down')
    report = dict(
        geometry='review' if overhang or short else 'clear',
        hardware_tested=False, setup=setup, inset_mm=inset, mm_per_px=scale,
        strokes=len(strokes), lower_lift_cycles=len(strokes),
        draw_mm=round(math.fsum(lengths), 6), between_strokes_mm=round(math.fsum(moves), 6),
        shortest_stroke_mm=round(min(lengths), 6), min_ink_clearance_mm=round(clearance, 9),
        review_strokes_1_based=dict(ink_outside_area=overhang, length_at_most_pen_width=short),
        discarded_digital_controls=dict(distinct_widths=len(widths), distinct_opacities=len(opacities),
                                        strokes_with_varying_pressure=varying))
    if overhang or short:
        return report, None
    # Each polyline starts with a lifted move, then one lower, trace and lift.
    # The approach to the first point and return home depend on the machine.
    return report, dict(format='fixed-pen-polylines@1', setup=setup,
                        per_path=['move_lifted_to_first', 'lower', 'trace_remaining', 'lift'],
                        paths_mm=paths)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter,
                                     epilog='Exit 0 for clear geometry, 1 for review, 2 for invalid input or I/O.')
    parser.add_argument('plan', type=Path)
    parser.add_argument('--area-mm', nargs=2, type=float, default=(200, 150), metavar=('WIDTH', 'HEIGHT'))
    parser.add_argument('--pen-mm', type=float, default=0.3)
    parser.add_argument('--inset-mm', type=float, default=0, help='inset the canvas on all sides before fitting')
    parser.add_argument('--motion', type=Path, help='write a new JSON path file only for clear geometry')
    args = parser.parse_args()
    try:
        report, motion = check(json.loads(args.plan.read_text(encoding='utf8')),
                               args.area_mm, args.pen_mm, args.inset_mm)
        print(json.dumps(report, indent=2, allow_nan=False))
        if motion is None:
            return 1
        if args.motion:
            with args.motion.open('x', encoding='utf8') as out:
                json.dump(motion, out, separators=(',', ':'), allow_nan=False)
        return 0
    except (ValueError, OverflowError, OSError) as exc:
        parser.error(str(exc))


if __name__ == '__main__':
    raise SystemExit(main())
