"""Exercise figure geometry and replay through the real stdio server.

Run with Python 3.10+ and Pillow after building storyseed. Default is a
short deterministic sample. --until requires an offset-aware ISO timestamp.
Each case can be replayed with --seed N --count 1.
"""
import argparse
import base64
import io
import json
import math
import os
from pathlib import Path
import random
import subprocess
import tempfile
import time
from datetime import datetime

from PIL import Image


class Server:
    def __init__(self, binary):
        self.proc = subprocess.Popen(
            [binary], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
            env={k: v for k, v in os.environ.items() if k != 'STORYSEED_LICENSE_KEY'},
            stderr=subprocess.DEVNULL,
        )
        self.seq = 0

    def rpc(self, method, **params):
        self.seq += 1
        data = dict(jsonrpc='2.0', method=method, params=params)
        if method != 'notifications/initialized':
            data['id'] = self.seq
        self.proc.stdin.write(json.dumps(data).encode() + b'\n')
        self.proc.stdin.flush()
        if 'id' in data:
            reply = json.loads(self.proc.stdout.readline())
            if 'error' in reply or reply.get('id') != self.seq:
                raise RuntimeError(str(reply)[:400])
            return reply['result']

    def call(self, name, /, **args):
        result = self.rpc('tools/call', name=name, arguments=args)
        if result.get('isError'):
            raise RuntimeError(str(result)[:400])
        if name == 'get_canvas':
            return base64.b64decode(next(x['data'] for x in result['content'] if x['type'] == 'image'))
        return json.loads(result['content'][0]['text'])

    def close(self):
        self.proc.stdin.close()
        try:
            self.proc.wait(timeout=5)
        except subprocess.TimeoutExpired:
            self.proc.kill()
            self.proc.wait()


def example(seed):
    rng = random.Random(seed)
    width, height = rng.choice([(96, 96), (320, 192), (256, 384), (271, 271),
                                (540, 320), (167, 470), (680, 680), (960, 544)])
    subject = ('person', 'cat', 'fox', 'person', 'person', 'person')[seed % 6]
    args = dict(subject=subject, mirror=bool(rng.randrange(2)),
                expression=rng.choice(['smile', 'closed', 'surprised']),
                style='skeleton' if seed % 7 == 0 else 'illustration',
                color=f'#{rng.randrange(1 << 24):06X}')
    if seed % 4:
        args['bounds'] = [rng.randrange(30), rng.randrange(30),
                          rng.randrange(71, 101), rng.randrange(71, 101)]
    if subject == 'person':
        args['head_scale'] = rng.choice([0.75, 1.25, round(rng.uniform(.75, 1.25), 4)])
        args['pose'] = rng.choice(['stand', 'wave', 'stride', 'jump'])
        for name in ('left_hand', 'right_hand', 'left_foot', 'right_foot'):
            if rng.random() < 0.56:
                args[name] = [rng.randrange(101), rng.randrange(101)]
    return width, height, args


def verify(report, args, png, width, height):
    image = Image.open(io.BytesIO(png)).convert('RGBA')
    assert image.size == (width, height), 'unexpected canvas dimensions'
    alpha = image.getchannel('A')
    rect = alpha.getbbox()
    assert rect, 'empty illustration'
    x, y, side, _ = report['frame']
    assert rect[0] >= x-2 and rect[1] >= y-2 and rect[2] <= x+side+2 and rect[3] <= y+side+2, rect
    pts = report['anchors']
    local = report['local_anchors']
    for k, (u, v) in local.items():
        assert 0 <= u <= 100 and 0 <= v <= 100, k
        if args['mirror']:
            u = 100-u
        assert math.dist(pts[k], [x+u*side/100, y+v*side/100]) < .001, k
        i, j = map(int, pts[k])
        assert alpha.crop((i-2, j-2, i+3, j+3)).getbbox(), f'unpainted {k}'
    if args['subject'] == 'person':
        for prefix in ('left_', 'right_'):
            for a, b, c in [('shoulder', 'elbow', 'hand'), ('hip', 'knee', 'foot')]:
                p, q, r = [local[prefix+k] for k in (a, b, c)]
                assert abs(math.dist(p, q)-math.dist(q, r)) < .001, 'bone length changed'
                key = prefix+c
                if key in args and key not in report['adjusted_targets']:
                    assert math.dist(r, args[key]) < .001, key
    return rect


def run_case(server, td, seed, replay):
    width, height, args = example(seed)
    server.call('create_project', project_name=f'pose{seed}', parent_dir=td)
    comp = server.call('create_composition', name='figure', width=width, height=height,
                       background='transparent')
    cid = dict(composition_id=comp['composition_id'])
    blank = server.call('get_canvas', **cid)
    before = server.call('inspect_canvas', **cid)
    preview = server.call('draw_figure', **cid, **args, preview_only=True, return_strokes=replay)
    assert before == server.call('inspect_canvas', **cid), 'preview mutated state'
    actual = server.call('draw_figure', **cid, **args)
    for key in ['anchors', 'local_anchors', 'frame', 'stroke_count', 'adjusted_targets']:
        assert preview[key] == actual[key], key
    png = server.call('get_canvas', **cid)
    rect = verify(actual, args, png, width, height)
    server.call('undo', **cid)
    assert server.call('get_canvas', **cid) == blank, 'incomplete undo'
    server.call('redo', **cid)
    assert server.call('get_canvas', **cid) == png, 'non-deterministic replay'
    if replay:
        server.call('undo', **cid)
        curves = preview['draw_curves']
        assert len(curves['strokes']) == actual['stroke_count'], 'wrong exported count'
        server.call('draw_curves', **curves)
        assert server.call('get_canvas', **cid) == png, 'different exported artwork'
    return len(actual['adjusted_targets']), rect


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('binary', type=Path)
    p.add_argument('--seed', type=int, default=0)
    stop = p.add_mutually_exclusive_group()
    stop.add_argument('--count', type=int, default=12)
    stop.add_argument('--until', type=datetime.fromisoformat)
    p.add_argument('--report', type=Path)
    p.add_argument('--replay', action='store_true', help='Repaint exported strokes and compare PNGs')
    opts = p.parse_args()
    if opts.until and not opts.until.tzinfo:
        p.error('--until needs an explicit time zone')
    if not __debug__:
        p.error('run without -O so checks are enabled')
    stop_time = opts.until.timestamp() if opts.until else None
    report = dict(first_seed=opts.seed, passed=0, failed=0, adjusted_targets=0, failures=[],
                  started=datetime.now().astimezone().isoformat())
    seed = opts.seed
    def save():
        report['updated'] = datetime.now().astimezone().isoformat()
        report['next_seed'] = seed
        if opts.report:
            opts.report.parent.mkdir(parents=True, exist_ok=True)
            tmp = opts.report.with_suffix('.tmp')
            tmp.write_text(json.dumps(report, indent=2), encoding='utf-8')
            tmp.replace(opts.report)
    def pending():
        return time.time() < stop_time if stop_time else seed < opts.seed + opts.count
    while pending():
        s = Server(opts.binary.resolve())
        try:
            s.rpc('initialize', protocolVersion='2025-06-18', capabilities={},
                  clientInfo=dict(name='figure-tests', version='1'))
            s.rpc('notifications/initialized')
            assert any(t['name'] == 'draw_figure' for t in s.rpc('tools/list')['tools'])
            with tempfile.TemporaryDirectory() as td:
                for _ in range(32):
                    if not pending():
                        break
                    try:
                        adjusted, _ = run_case(s, td, seed, opts.replay)
                        report['adjusted_targets'] += adjusted
                        report['passed'] += 1
                    except (AssertionError, RuntimeError) as error:
                        report['failed'] += 1
                        if len(report['failures']) < 12:
                            report['failures'].append(dict(seed=seed, error=str(error), case=example(seed)))
                        if report['failed'] >= 12:
                            save()
                            raise
                    seed += 1
                    if seed % 10 == 0 or report['failed']:
                        save()
        finally:
            s.close()
    report['finished'] = True
    save()
    print(json.dumps(report, indent=2))
    if report['failed']:
        raise SystemExit(1)


if __name__ == '__main__':
    main()
