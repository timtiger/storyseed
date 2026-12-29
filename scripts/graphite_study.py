"""Make an editable graphite study or replay it without the source scan."""
import argparse
import base64
from contextlib import contextmanager
import json
from pathlib import Path
import subprocess
import tempfile


@contextmanager
def session(binary):
    with subprocess.Popen([str(binary)], stdin=subprocess.PIPE, stdout=subprocess.PIPE) as proc:
        seq = 0

        def rpc(method, **params):
            nonlocal seq
            seq += 1
            msg = dict(jsonrpc='2.0', method=method, params=params)
            if method != 'notifications/initialized':
                msg['id'] = seq
            proc.stdin.write(json.dumps(msg, allow_nan=False).encode() + b'\n')
            proc.stdin.flush()
            if 'id' in msg:
                line = proc.stdout.readline()
                if not line:
                    raise RuntimeError('StorySeed closed the connection')
                reply = json.loads(line)
                if reply.get('id') != seq or 'error' in reply:
                    raise RuntimeError(str(reply)[:400])
                return reply['result']

        def call(name, /, **args):
            result = rpc('tools/call', name=name, arguments=args)
            if result.get('isError'):
                raise RuntimeError(str(result)[:400])
            if name == 'get_canvas':
                return base64.b64decode(next(x['data'] for x in result['content'] if x['type'] == 'image'))
            return json.loads(result['content'][0]['text'])

        try:
            rpc('initialize', protocolVersion='2025-06-18', capabilities={},
                clientInfo=dict(name='graphite-study', version='1'))
            rpc('notifications/initialized')
            yield call
        finally:
            proc.stdin.close()


def create(call, path, canvas):
    call('create_project', parent_dir=str(path.resolve().parent), project_name=path.name)
    return call('create_composition', name='Study', **canvas)['composition_id']


def draw(call, cid, strokes):
    for i in range(0, len(strokes), 96):
        call('draw_curves', composition_id=cid, units='px', strokes=strokes[i:i+96])
    return call('get_canvas', composition_id=cid)


def proof(binary, plan):
    with tempfile.TemporaryDirectory() as tmp, session(binary) as call:
        cid = create(call, Path(tmp) / 'Proof', plan['canvas'])
        return draw(call, cid, plan['strokes'])


def replay(binary, plan, project):
    if project.exists():
        raise FileExistsError(project)
    if not all(s['brush'] == 'graphite' for s in plan['strokes']):
        raise ValueError('expected only graphite paths')
    with session(binary) as call:
        cid = create(call, project, plan['canvas'])
        final = draw(call, cid, plan['strokes'])
        if plan['strokes']:
            call('undo', composition_id=cid)
            call('redo', composition_id=cid)
            if final != call('get_canvas', composition_id=cid):
                raise RuntimeError('undo/redo changed the drawing')
        call('save_project')
        call('export_composition', composition_id=cid, filename='study.png')
        if (project / 'exports' / 'study.png').read_bytes() != final:
            raise RuntimeError('export changed the drawing')
    with session(binary) as call:
        call('open_project', project_root=str(project.resolve()))
        if final != call('get_canvas', composition_id=cid):
            raise RuntimeError('reopening the project changed the drawing')
    return final


def reference(path, crop, side, paper):
    import cv2 as cv
    import numpy as np
    from assess_graphite import rect

    encoded = np.frombuffer(path.read_bytes(), np.uint8)
    raw = cv.imdecode(encoded, cv.IMREAD_UNCHANGED) if encoded.size else None
    if raw is None or raw.dtype != np.uint8 or raw.ndim == 3 and raw.shape[2] != 3:
        raise ValueError('use an opaque 8-bit RGB or grayscale image')
    del raw
    gray = cv.imdecode(encoded, cv.IMREAD_GRAYSCALE | cv.IMREAD_IGNORE_ORIENTATION)
    if crop is not None:
        gray = gray[rect(crop, gray.shape[1::-1])]
    factor = side / max(gray.shape)
    size = tuple(round(n*factor) for n in gray.shape[::-1])
    if min(size) < 64 or max(size) > 4096:
        raise ValueError('choose a crop and size giving 64–4096 px on both axes')
    gray = cv.resize(gray, size, interpolation=cv.INTER_AREA)
    if paper is None:
        paper = int(np.percentile(gray, 85))
    if not 64 <= paper <= 255:
        raise ValueError('paper must be 64–255, use --paper for very dark scans')
    return gray, paper


def map_tones(gray, paper, floor, exponent):
    """Map a continuous-tone reference to a chosen graphite interval."""
    import numpy as np

    if not 30 <= floor < paper or not .1 <= exponent <= 4:
        raise ValueError('need 30 <= dark point < paper and an exponent from 0.1 to 4')
    a, b = np.percentile(gray, [.5, 99.9])
    if b <= a:
        raise ValueError('tonal mapping needs contrast, omit --map-tones on a flat reference')
    v = np.clip((gray.astype(np.float32)-float(a))/float(b-a), 0., 1.)
    return np.rint(floor + (paper-floor)*v**exponent).astype(np.uint8)


def paper_color(path, crop, paper):
    """Sample a single sheet colour. Never send any part of the scan to the engine."""
    import cv2 as cv
    import numpy as np
    from assess_graphite import rect

    bgr = cv.imdecode(np.frombuffer(path.read_bytes(), np.uint8), cv.IMREAD_COLOR | cv.IMREAD_IGNORE_ORIENTATION)
    if crop is not None:
        bgr = bgr[rect(crop, bgr.shape[1::-1])]
    gray = cv.cvtColor(bgr, cv.COLOR_BGR2GRAY)
    sample = bgr[cv.inRange(gray, paper-1, paper+1) != 0]
    if not len(sample):
        return '#' + ('%02X' % paper)*3
    rgb = np.rint(np.median(sample, axis=0)[::-1]).astype(int)
    # Calibrate against the same grayscale PNG decoder used in proofing.
    for offset in (0, 1, -1, 2, -2):
        candidate = (rgb + offset).clip(0, 255).astype(np.uint8)
        pixel = candidate[::-1].reshape((1, 1, 3))
        if cv.imdecode(cv.imencode('.png', pixel)[1], 0)[0, 0] == paper:
            return '#' + ''.join('%02X' % n for n in candidate)
    return '#' + ('%02X' % paper)*3


def study(binary, gray, paper, budget, seed, settings, checkpoint=None, background=None):
    import cv2 as cv
    import numpy as np
    from graphite_paths import passes

    if not 1 <= budget <= 100000:
        raise ValueError('budget must be 1–100000')
    h, w = gray.shape
    canvas = dict(width=w, height=h, background=background or '#' + ('%02X' % paper)*3)
    doc = dict(canvas=canvas, strokes=[], groups={})
    stream = passes(gray, paper, budget, np.random.default_rng(seed), settings)
    with tempfile.TemporaryDirectory() as tmp, session(binary) as call:
        cid = create(call, Path(tmp) / 'Work', canvas)
        png = call('get_canvas', composition_id=cid)
        pixels = None
        while True:
            try:
                name, batch = stream.send(pixels)
            except StopIteration:
                break
            doc['groups'][name] = len(doc['strokes'])
            doc['strokes'].extend(batch)
            png = draw(call, cid, batch)
            pixels = cv.imdecode(np.frombuffer(png, np.uint8), cv.IMREAD_GRAYSCALE)
            if pixels.shape != gray.shape:
                raise ValueError('rendered canvas and input have different sizes')
            if checkpoint:
                checkpoint(name, doc, png)
    return doc, png


def existing_plan(path):
    """Only accept plans with explicit pressure and a solid paper colour."""
    import cv2 as cv
    import numpy as np

    doc = json.loads(path.read_text(encoding='utf8'))
    canvas = doc['canvas']
    bg = canvas['background']
    if len(bg) != 7 or bg[0] != '#':
        raise ValueError('rebalancing requires solid #RRGGBB paper')
    pixel = np.frombuffer(bytes.fromhex(bg[1:]), np.uint8)[::-1].reshape((1, 1, 3))
    paper = int(cv.imdecode(cv.imencode('.png', pixel)[1], 0)[0, 0])
    for mark in doc['strokes']:
        if (mark.get('brush') != 'graphite' or mark.get('color') != '#241B18'
                or not isinstance(mark.get('pressure'), list)
                or len(mark['pressure']) != len(mark['points']) or len(mark['points']) < 2
                or any(len(pt) != 2 for pt in mark['points'])
                or not 0 < mark.get('opacity', 0) <= 1 or not mark.get('width', 0) > 0):
            raise ValueError('expected explicit graphite width, opacity and pressure per point')
    return doc, max(canvas['width'], canvas['height']), paper


def diagnostics(gray, paper, png):
    """Return differences in canvas coordinates, including unsigned and signed deviations."""
    import cv2 as cv
    import numpy as np
    from assess_graphite import evaluate, features

    output = cv.imdecode(np.frombuffer(png, np.uint8), 0)
    if output.shape != gray.shape:
        raise ValueError('canvas shape differs from reference')
    h, w = gray.shape
    size = ((w+1)//2, (h+1)//2)

    def normalized(image):
        small = cv.resize(image, size, interpolation=cv.INTER_AREA)
        return features(np.maximum(0, paper - small.astype(np.float32)))

    report, _ = evaluate(normalized(gray), normalized(output), {})
    for spot in report['hotspots']:
        x, y, dx, dy = spot.pop('box')
        x0, x1 = [round(n*w/size[0]) for n in (x, x+dx)]
        y0, y1 = [round(n*h/size[1]) for n in (y, y+dy)]
        spot['canvas_xywh'] = [x0, y0, x1-x0, y1-y0]
        light, dark = spot['lighter'], spot['darker']
        spot['hint'] = ('check_alignment' if min(light, dark) >= .5*max(light, dark)
                        else 'check_missing_marks' if light > dark else 'check_excess_pressure')
    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('binary', type=Path)
    parser.add_argument('input', type=Path)
    parser.add_argument('output', type=Path, help='new folder')
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument('--replay', action='store_true', help='input is a plan.json, no scan needed')
    mode.add_argument('--from-plan', type=Path, help='start from a previous study, preserving paths unless --align is requested')
    mode.add_argument('--match-paper', action='store_true', help='sample a single paper colour from the scan')
    parser.add_argument('--crop', nargs=4, type=int, metavar=('X', 'Y', 'WIDTH', 'HEIGHT'))
    parser.add_argument('--side', type=int, help='longer edge in pixels (default 1440)')
    parser.add_argument('--paper', type=int)
    parser.add_argument('--map-tones', nargs=2, type=float, metavar=('DARK', 'POWER'),
                        help='remap the target brightness before planning and scoring')
    parser.add_argument('--crosshatch', action='store_true', help='shade continuous tones with four crossed passes')
    parser.add_argument('--budget', type=int, help='maximum pencil marks (default 4800)')
    parser.add_argument('--extra', type=int, default=0, help='separate limit for optional contour touch-ups')
    parser.add_argument('--align', type=int, default=0, metavar='PASSES',
                        help='optionally refine control points within 2 px and rebalance pressure')
    parser.add_argument('--seed', type=int, help='nonnegative hatch seed (default 762)')
    parser.add_argument('--rounds', type=int, help='maximum rebalancing passes before touch-ups (default 8)')
    parser.add_argument('--polish', type=int, default=0, help='revisit pressure after touch-ups (requires --extra)')
    parser.add_argument('--optical', action='store_true', help='use the experimental log-density control')
    args = parser.parse_args()
    binary = args.binary.resolve(strict=True)
    if args.replay:
        if (args.extra or args.polish or args.optical or args.align or args.map_tones or args.crosshatch or any(x is not None for x in
                (args.side, args.paper, args.budget, args.crop, args.rounds, args.seed))):
            parser.error('replay takes the stored paths and canvas without adjustments')
        doc = json.loads(args.input.read_text(encoding='utf8'))
        replay(binary, doc, args.output)
    else:
        import cv2 as cv
        from graphite_paths import Settings
        from graphite_refine import refine, touch_up

        rounds = 8 if args.rounds is None else args.rounds
        if not 0 <= rounds <= 50 or not 0 <= args.polish <= 50:
            parser.error('choose 0–50 rebalancing passes')
        if args.polish and not args.extra:
            parser.error('--polish requires --extra')
        if not 0 <= args.align <= 20:
            parser.error('choose 0–20 alignment passes')
        if args.optical and args.align:
            parser.error('alignment uses coverage, omit --optical')
        if args.seed is not None and args.seed < 0:
            parser.error('use a nonnegative seed')
        cv.setNumThreads(3)
        if args.from_plan:
            if args.crosshatch:
                parser.error('--crosshatch requires planning new paths')
            if any(x is not None for x in (args.side, args.paper, args.budget, args.seed)):
                parser.error('paper, size and existing marks come from --from-plan')
            doc, side, paper = existing_plan(args.from_plan)
            gray, paper = reference(args.input, args.crop, side, paper)
            if gray.shape != (doc['canvas']['height'], doc['canvas']['width']):
                parser.error('crop does not match the existing plan')
        else:
            if args.budget is not None and not 1 <= args.budget <= 100000:
                parser.error('budget must be 1–100000')
            gray, paper = reference(args.input, args.crop, 1440 if args.side is None else args.side, args.paper)
        if args.map_tones:
            gray = map_tones(gray, paper, *args.map_tones)
        limit = len(doc['strokes']) if args.from_plan else args.budget or 4800
        if args.extra < 0 or args.extra + limit > 100000:
            parser.error('extra must be nonnegative and the combined budget at most 100000')
        args.output.mkdir(parents=True, exist_ok=False)

        def checkpoint(name, doc, png):
            print(name, len(doc['strokes']), flush=True)
            (args.output / (name + '.png')).write_bytes(png)

        if args.from_plan:
            png = proof(binary, doc)
        else:
            bg = paper_color(args.input, args.crop, paper) if args.match_paper else None
            seed = 762 if args.seed is None else args.seed
            doc, png = study(binary, gray, paper, args.budget or 4800, seed,
                             Settings(crosshatch=args.crosshatch), checkpoint, bg)
            (args.output / 'initial.json').write_text(json.dumps(doc, separators=(',', ':')), encoding='utf8')
        checkpoint('initial', doc, png)
        before = diagnostics(gray, paper, png)

        def render(plan):
            return proof(binary, plan)

        doc, png, log = refine(doc, png, gray, paper, rounds, render, checkpoint, optical=args.optical)
        added, polished = [], []
        if args.extra:
            checkpoint('balanced', doc, png)
            count = len(doc['strokes'])
            doc, png, added = touch_up(doc, png, gray, paper, args.extra, render, Settings(), checkpoint)
            if args.polish and len(doc['strokes']) > count:
                doc, png, polished = refine(doc, png, gray, paper, args.polish, render,
                    lambda name, plan, image: checkpoint('polish-' + name, plan, image), optical=args.optical)
        alignment = []
        if args.align:
            from graphite_align import align
            checkpoint('before-align', doc, png)
            doc, png, alignment = align(doc, png, gray, paper, args.align, render, checkpoint)
        report = dict(paper=paper, signal='density' if args.optical else 'coverage', alignment=alignment,
                      map_tones=args.map_tones, crosshatch=args.crosshatch if not args.from_plan else None,
                      strokes=len(doc['strokes']), extra=added, polish=polished, initial=before,
                      final=diagnostics(gray, paper, png))
        (args.output / 'diagnostics.json').write_text(json.dumps(report, indent=2, allow_nan=False), encoding='utf8')
        (args.output / 'passes.json').write_text(json.dumps(log, indent=2), encoding='utf8')
        (args.output / 'plan.json').write_text(json.dumps(doc, separators=(',', ':')), encoding='utf8')
        if replay(binary, doc, args.output / 'Study') != png:
            raise RuntimeError('independent replay differs from last pass')
    print(len(doc['strokes']), 'strokes, replay verified')


if __name__ == '__main__':
    main()
