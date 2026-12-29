"""Offline index of paired trials. Never consulted by the renderer."""
import argparse
import json
import sqlite3
from contextlib import closing
from hashlib import sha256
from pathlib import Path


def compact(value):
    return json.dumps(value, sort_keys=True, allow_nan=False, separators=(',', ':'))


def ingest(db, run):
    # One observation per target, recipe set and run conditions. Renaming a file adds no votes.
    trials = run['trials']
    choices = [t['id'] for t in trials]
    if len(set(choices)) != len(choices) or run['selected'] not in choices:
        raise ValueError('inconsistent candidates')
    conditions = {k: run[k] for k in ('policy', 'finish', 'paper', 'shape_hw', 'target_sha256',
                                       'rounds', 'budget', 'seed')}
    conditions['candidates'] = [(t['id'], t['settings']) for t in trials]
    conditions['source'] = run['source']['kind']
    key = sha256(compact(conditions).encode()).hexdigest()
    results = compact(dict(selected=run['selected'], png=run['png_sha256'], trials=trials))
    prev = db.execute('SELECT results FROM evidence WHERE experiment=?', (key,)).fetchone()
    if prev:
        if prev[0] != results:
            raise ValueError('same configuration produced different results, check versions or replay')
        return False
    db.execute('INSERT INTO evidence VALUES (?,?,?,?,?,?,?,?,?)', (
        key, run['policy'], run['finish'], conditions['source'], compact(choices),
        run['target_sha256'], run['selected'], compact(conditions), results))
    return True


def index(database, paths):
    with closing(sqlite3.connect(database)) as db, db:
        db.execute('''CREATE TABLE IF NOT EXISTS evidence (
            experiment TEXT PRIMARY KEY, policy TEXT, finish TEXT, source TEXT, candidates TEXT,
            target TEXT, selected TEXT, conditions TEXT, results TEXT)''')
        db.execute('''CREATE INDEX IF NOT EXISTS by_task ON evidence
                      (policy, finish, source, candidates, target, selected)''')
        added = 0
        for path in paths:
            added += ingest(db, json.loads(path.read_text(encoding='utf8')))
        db.row_factory = sqlite3.Row
        rows = db.execute('''SELECT policy, finish, source, candidates, count(*) AS runs,
                          count(DISTINCT target) AS targets FROM evidence
                          GROUP BY policy, finish, source, candidates
                          ORDER BY policy, finish, source, candidates''')
        return dict(added=added, groups=[dict(row, candidates=json.loads(row['candidates'])) for row in rows])


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('database', type=Path)
    parser.add_argument('runs', type=Path, nargs='*', help='explicit run.json files to add')
    args = parser.parse_args()
    print(json.dumps(index(args.database, args.runs), indent=2))
