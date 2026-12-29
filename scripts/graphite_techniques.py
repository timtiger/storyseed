"""Bounded, versioned graphite recipes. No runtime search through study history."""
from dataclasses import asdict, dataclass
from hashlib import sha256

import numpy as np

from graphite_paths import Settings
from graphite_refine import refine
from graphite_study import diagnostics, proof, study


@dataclass(frozen=True)
class Recipe:
    id: str
    label: str
    settings: Settings
    caution: str


FOLLOW = Recipe('flow@1', '顺形排线', Settings(), '大面积暗部可能挤占中间调的笔数')
CROSS = Recipe('cross@1', '交叉排线', Settings(crosshatch=True), '留白处可能有多余的排线')
# Curated entries only. Order is the tie breaker, never inferred from run frequency.
ROUTES = {'line': (FOLLOW, CROSS), 'shaded': (CROSS, FOLLOW)}
POLICY = 'graphite-fit@1'
ROUNDS = 3


def shortlist(goal):
    if goal not in ROUTES:
        raise ValueError('finish must be line or shaded')
    choices = ROUTES[goal]
    if not 1 <= len(choices) <= 2 or len({x.id for x in choices}) != len(choices):
        raise ValueError('expected one or two distinct recipes')
    return choices


def rank(goal, metrics):
    """Lower is better. Edge F1 only applies when the target has detected edges."""
    tone, detail = metrics['tone_mae'], metrics['detail_mae']
    paper = metrics['extra_on_paper'] or 0.
    if goal == 'shaded':
        return tone + .5 * metrics['broad_mae'] + detail + paper
    if goal != 'line':
        raise ValueError('unknown finish')
    recall = metrics.get('edge_recall_pct')
    penalty = 0.
    if recall is not None:
        precision = metrics['edge_precision_pct'] or 0.
        f1 = 2 * precision * recall / (precision + recall) if precision + recall else 0.
        penalty = .2 * (100 - f1)
    return detail + .5 * tone + 2 * paper + penalty


def compete(binary, gray, paper, goal, budget, seed, save_trial=None):
    choices = shortlist(goal)
    if gray.ndim != 2 or gray.dtype != np.uint8 or min(gray.shape) < 64 or not 64 <= paper <= 255:
        raise ValueError('expected 8-bit grayscale and a valid paper brightness')
    if not 1 <= budget <= 100000 or seed < 0:
        raise ValueError('invalid stroke limit or seed')
    target = np.minimum(gray, paper)
    if int(target.min()) >= paper - 8:
        raise ValueError('no measurable graphite on this paper')
    target.flags.writeable = False
    run = dict(policy=POLICY, finish=goal, paper=paper, budget=budget, seed=seed,
               rounds=ROUNDS, shape_hw=list(target.shape), target_sha256=sha256(target).hexdigest(), trials=[])
    best = None
    for recipe in choices:
        plan, png = study(binary, target, paper, budget, seed, recipe.settings)
        trial = dict(id=recipe.id, label=recipe.label, caution=recipe.caution, settings=asdict(recipe.settings),
                     strokes=len(plan['strokes']))
        run['trials'].append(trial)
        if not trial['strokes']:
            trial['rejected'] = 'no strokes'
            continue
        plan, png, steps = refine(plan, png, target, paper, ROUNDS, lambda doc: proof(binary, doc))
        report = diagnostics(target, paper, png)
        metrics = report['total']
        if not metrics['reference_area_px']:
            raise ValueError('no measurable subject at evaluation resolution')
        score = round(rank(goal, metrics), 6)
        trial.update(score=score, metrics=metrics, pressure=steps)
        if save_trial:
            save_trial(recipe.id, png)
        if best is None or score < best[0]:
            best = (score, recipe, plan, png, report)
    if best is None:
        raise ValueError('neither recipe produced strokes')
    _, recipe, plan, png, report = best
    run.update(selected=recipe.id, hotspots=report['hotspots'], png_sha256=sha256(png).hexdigest())
    return plan, png, run
