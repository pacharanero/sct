#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
# SPDX-License-Identifier: AGPL-3.0-or-later
"""Paired synthetic HTTP latency guard for two trusted local sct binaries."""

import argparse
from contextlib import ExitStack
from datetime import datetime, timezone
import json
import math
import os
from pathlib import Path
import platform
import statistics
import tempfile
from urllib.parse import urlencode

from measure import REQUESTS, SYSTEM, dataset, digest, sample, server, synthetic


CASES = dict(REQUESTS)
CASES['validate'] = '/CodeSystem/$validate-code?' + urlencode(dict(url=SYSTEM, code='22298006'))
for name, code in [('member', '46635009'), ('non-member', '22298006')]:
    CASES[name] = '/ValueSet/$validate-code?' + urlencode(dict(
        url=SYSTEM + '?fhir_vs=ecl/<<73211009', system=SYSTEM, code=code))

BLOCKS = 10
SAMPLES = 150
WARMUP = 10
LIMIT = 1.05


def order(block):
    a, b = ('base', 'candidate') if block % 2 == 0 else ('candidate', 'base')
    return a, b, b, a


def summarise(windows, percentile):
    if len(windows) != BLOCKS * 4:
        raise ValueError('Incomplete paired comparison')
    logs = []
    for block in range(BLOCKS):
        group = windows[block * 4:block * 4 + 4]
        if tuple(w['target'] for w in group) != order(block):
            raise ValueError('Unexpected paired window order')
        rates = {'base': [], 'candidate': []}
        for window in group:
            times = sorted(window['ns'])
            if len(times) != SAMPLES or times[0] <= 0:
                raise ValueError('Invalid latency samples')
            rates[window['target']].append(times[math.ceil(percentile * SAMPLES) - 1])
        logs.append(math.log(statistics.mean(rates['candidate']) / statistics.mean(rates['base'])))
    centre = statistics.mean(logs)
    # Two-sided Student t interval, nine degrees of freedom. Windows in the
    # same block are paired, not four independent observations.
    half = 2.262157 * statistics.stdev(logs) / math.sqrt(BLOCKS)
    bounds = [math.exp(centre - half), math.exp(centre + half)]
    return dict(ratio=math.exp(centre), ci95=bounds, slower=bounds[0] > LIMIT)


def compare(binaries, work):
    env = {'HOME': str(work), 'SCT_DATA_HOME': str(work), 'PATH': os.environ['PATH']}
    db = synthetic(binaries['base'], work, env)
    db_hash = digest(db)
    concepts, ids = dataset(db)
    if '22298006' in ids:
        raise ValueError('Unexpected non-member in synthetic hierarchy')
    signatures = {}
    samples = {case: [] for case in CASES}
    with ExitStack() as cleanup:
        clients = {}
        for target, binary in binaries.items():
            client, pool = cleanup.enter_context(server(binary, db, work, env))
            if pool != 8:
                raise ValueError('Both servers must support an eight-connection pool')
            clients[target] = client
            for case in CASES:
                sample(client, case, ids, signatures, 1, 0, CASES)
        for block in range(BLOCKS):
            for case in CASES:
                for target in order(block):
                    window = sample(clients[target], case, ids, signatures, SAMPLES, WARMUP, CASES)
                    samples[case].append(dict(target=target, **window))
    if digest(db) != db_hash or dataset(db) != (concepts, ids):
        raise ValueError('Database changed during comparison')
    summary = {case: {key: summarise(windows, q) for key, q in [('p50', .5), ('p95', .95)]}
               for case, windows in samples.items()}
    return dict(schema='sct-serve-paired/1', measured=datetime.now(timezone.utc).isoformat(),
                platform=platform.platform(), python=platform.python_version(),
                binaries={k: digest(v) for k, v in binaries.items()},
                dataset='synthetic', db_sha256=db_hash, concepts=concepts, requests=CASES,
                clients=1, pool=8, warmup=WARMUP, limit=LIMIT, samples=samples, summary=summary)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('base', type=Path)
    parser.add_argument('candidate', type=Path)
    parser.add_argument('--out', required=True, type=Path)
    parser.add_argument('--enforce', action='store_true', help='fail on a slowdown on controlled hardware')
    args = parser.parse_args()
    binaries = {k: getattr(args, k).resolve(strict=True) for k in ('base', 'candidate')}
    if args.out.exists():
        parser.error('Choose a new output filename')
    with tempfile.TemporaryDirectory() as temp:
        report = compare(binaries, Path(temp))
    with args.out.open('x') as f:
        json.dump(report, f)
        f.write('\n')
    flagged = False
    print('Synthetic HTTP latency: candidate / base (lower is faster)')
    for case, values in report['summary'].items():
        for metric, result in values.items():
            low, high = result['ci95']
            flag = ' SLOWER' if result['slower'] else ''
            flagged |= result['slower']
            print(f"{case} {metric}: {result['ratio']:.3f} (95% CI {low:.3f} to {high:.3f}){flag}")
    if flagged and args.enforce:
        raise SystemExit(1)
