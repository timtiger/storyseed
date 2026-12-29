"""Build a new editable graphite project from fruit names or a local study."""
import argparse
import json
from pathlib import Path

import cv2 as cv

from graphite_scene import PAPER, scene
from graphite_study import reference, replay
from graphite_techniques import compete


def create(binary, folder, *, fruits=None, light='left', finish='shaded',
           scan=None, paper=None, budget=3600, seed=762):
    if folder.exists():
        raise FileExistsError(folder)
    if scan is None:
        if paper is not None:
            raise ValueError('paper is only available for scans')
        if fruits is None:
            fruits = ['pear', 'apple', 'plum']
        gray, paper = scene(fruits, light, finish), PAPER
        source = dict(kind='still-life@1', fruits=fruits, light=light)
    else:
        if fruits is not None or light != 'left':
            raise ValueError('scan and fruit composition options are exclusive')
        gray, paper = reference(scan, None, 1200, paper)
        source = dict(kind='scan@1', file=scan.name)
    binary = binary.resolve(strict=True)
    previews = {}
    plan, png, run = compete(binary, gray, paper, finish, budget, seed, previews.__setitem__)
    run['source'] = source
    folder.mkdir(parents=True, exist_ok=False)
    for name, preview in previews.items():
        (folder / (name + '.png')).write_bytes(preview)
    (folder/'plan.json').write_text(json.dumps(plan, separators=(',', ':'), allow_nan=False), encoding='utf8')
    project = folder/'Study'
    if replay(binary, plan, project) != png:
        raise RuntimeError('project differs from selected trial')
    (folder/'run.json').write_text(json.dumps(run, ensure_ascii=False, indent=2, allow_nan=False), encoding='utf8')
    selected = next(t for t in run['trials'] if t['id'] == run['selected'])
    criterion = '明暗、细节和留白' if finish == 'shaded' else '轮廓、细节、深浅和留白'
    return dict(technique=selected['id'], strokes=selected['strokes'],
                reason=f"按{criterion}比较，选用{selected['label']}。分数越低越接近目标。",
                scores={t['id']: t.get('score') for t in run['trials']}, check=selected['caution'],
                project=str(project.resolve()), image=str((project/'exports/study.png').resolve()),
                record=str((folder/'run.json').resolve()))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('binary', type=Path)
    parser.add_argument('folder', type=Path)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument('--fruits', nargs='+', choices=['pear', 'apple', 'plum'])
    mode.add_argument('--scan', type=Path)
    parser.add_argument('--paper', type=int)
    parser.add_argument('--light', choices=['left', 'right'], default='left')
    parser.add_argument('--finish', choices=['line', 'shaded'], default='shaded')
    parser.add_argument('--budget', type=int, default=3600)
    parser.add_argument('--seed', type=int, default=762)
    cv.setNumThreads(3)
    print(json.dumps(create(**vars(parser.parse_args())), ensure_ascii=False, indent=2))
