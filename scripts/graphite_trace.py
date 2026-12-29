"""Inspect pencil paths on real StorySeed checkpoints. Needs only Python 3.10+ and StorySeed."""
import argparse
import hashlib
import json
from pathlib import Path
import tempfile

from graphite_study import create, draw, session


def checkpoints(plan, step):
    count = len(plan['strokes'])
    if count == 0 or step < 1:
        raise ValueError('need a nonempty pencil plan and a positive step')
    # Every named pass ends on an actual captured frame, even between ticks.
    ends = set(range(step, count, step)) | {count}
    # Make the first few strokes easy to follow, even for large drawings.
    ends.update(range(1, min(count, 6)+1))
    ends.update(v for v in plan.get('groups', {}).values() if type(v) is int and 0 < v < count)
    return sorted(ends)


def trace(binary, recipe, out, step=None, expected=None, title=None):
    plan = json.loads(recipe.read_text(encoding='utf8'))
    strokes = plan['strokes']
    if not all(s['brush'] == 'graphite' and len(s['pressure']) == len(s['points']) for s in strokes):
        raise ValueError('use a graphite study plan with per-point pressure')
    if step is None:
        step = max(1, (len(strokes)+49)//50)
    ends = checkpoints(plan, step)
    template = Path(__file__).with_name('graphite_trace.html').read_text(encoding='utf8')
    out.mkdir(parents=True, exist_ok=False)
    frames = out / 'frames'
    frames.mkdir()
    with tempfile.TemporaryDirectory() as tmp, session(binary) as call:
        cid = create(call, Path(tmp) / 'Proof', plan['canvas'])
        start = 0
        for end in ends:
            png = draw(call, cid, strokes[start:end])
            (frames / f'{end}.png').write_bytes(png)
            start = end
    if expected is not None and png != expected.read_bytes():
        raise RuntimeError('last checkpoint differs from expected PNG')
    # Keep the export local: all image names are integer counts, independent of the input path.
    data = dict(plan=plan, ends=ends, title=title or '石墨笔路', sha256=hashlib.sha256(png).hexdigest())
    encoded = json.dumps(data, ensure_ascii=True, allow_nan=False, separators=(',', ':')).replace('<', r'\u003c')
    (out / 'index.html').write_text(template.replace('/*RECORD*/', encoded), encoding='utf8')
    return data['sha256'], len(ends)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('binary', type=Path)
    parser.add_argument('recipe', type=Path)
    parser.add_argument('output', type=Path)
    parser.add_argument('--step', type=int, help='maximum strokes between real frames (default about 50 frames)')
    parser.add_argument('--expected', type=Path, help='check exact final PNG')
    parser.add_argument('--title')
    args = parser.parse_args()
    digest, count = trace(args.binary.resolve(strict=True), args.recipe, args.output,
                          args.step, args.expected, args.title)
    print(count, 'frames, final SHA-256', digest)


if __name__ == '__main__':
    main()
