#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
# SPDX-License-Identifier: AGPL-3.0-or-later

"""Generate two local search probes from an independently authored Synthea snapshot.

See spec/commands/bench.md. Class names are synthetic workflow states, not search
logs. Do not distribute generated cases, descriptions or ranked results.
"""

import argparse
from collections import defaultdict
import hashlib
import json
from pathlib import Path
import re
import sqlite3
import tarfile

from history.sqlite_paths import checked_database


ARCHIVE_SHA = '9550e8cca393d18d5bbe92c3305a8e2e8d7bbfeb989bf36c34c0b7b3e6659193'
KINDS = {'ConditionOnset': 'synthetic-condition', 'Procedure': 'synthetic-procedure'}
STOP = set('with from onset procedure disorder patient other'.split())


def states(archive):
    claims = defaultdict(set)
    with tarfile.open(archive) as tar:
        for item in tar:
            if not (item.isfile() and '/src/main/resources/modules/' in item.name
                    and item.name.endswith('.json')):
                continue
            module = json.load(tar.extractfile(item))
            for name, state in module.get('states', {}).items():
                kind = state.get('type')
                codes = state.get('codes', [])
                if kind not in KINDS or len(codes) != 1 or codes[0].get('system') != 'SNOMED-CT':
                    continue
                text = ' '.join(name.lower().replace('_', ' ').split())
                claims[text].add((str(codes[0]['code']), kind, codes[0].get('display', '')))
    return claims


def select(claims, db, prior):
    seen = {code for case in prior for code in case['expected_ids']}
    excluded = {' '.join(case['query'].lower().split()) for case in prior}
    groups = {kind: [] for kind in KINDS}
    # Freeze order without using scores, model identity or archive traversal order.
    for query in sorted(claims, key=lambda s: hashlib.sha256(s.encode()).digest()):
        if len(claims[query]) != 1 or query in excluded or not re.fullmatch('[a-z -]+', query):
            continue
        code, kind, display = next(iter(claims[query]))
        if code in seen or len(groups[kind]) == 100:
            continue
        words = set(re.findall('[a-z]{4,}', query)) - STOP
        if not words.intersection(re.findall('[a-z]{4,}', display.lower())):
            continue
        row = db.execute('SELECT preferred_term FROM concepts WHERE id=? AND active=1', (code,)).fetchone()
        if not row or query == ' '.join(row[0].lower().split()):
            continue
        groups[kind].append(dict(id='synthea-' + code, query=query, expected_ids=[code], classes=[KINDS[kind]]))
        seen.add(code)
    if any(len(group) != 100 for group in groups.values()):
        raise ValueError('not enough distinct active concepts for a complete comparison')
    return groups


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ('archive', 'db', 'guideline-report', 'output-dir'):
        parser.add_argument('--' + arg, type=Path, required=True)
    args = parser.parse_args()
    with args.archive.open('rb') as stream:
        if hashlib.file_digest(stream, 'sha256').hexdigest() != ARCHIVE_SHA:
            parser.error('unexpected Synthea archive digest')
    prior = json.loads(args.guideline_report.read_text())
    if prior['corpus']['name'] != 'r62-guideline-derived' or len(prior['cases']) != 67:
        parser.error('expected a complete R62 guideline report')
    path = checked_database(args.db, [args.archive, args.guideline_report])
    with sqlite3.connect(path.as_uri() + '?mode=ro', uri=True) as db:
        groups = select(states(args.archive), db, prior['cases'])
    args.output_dir.mkdir(mode=0o700, parents=True, exist_ok=False)
    for kind, cases in groups.items():
        corpus = dict(version=1, name='synthea-' + kind, cases=cases)
        path = args.output_dir / (KINDS[kind] + '.json')
        path.write_text(json.dumps(corpus, indent=2) + '\n')
        print(path.name, len(cases), hashlib.sha256(path.read_bytes()).hexdigest())


if __name__ == '__main__':
    main()
