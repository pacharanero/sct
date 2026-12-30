#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
# SPDX-License-Identifier: AGPL-3.0-or-later
"""Replay the same warm FHIR requests against trusted local sct executables."""

import argparse
from contextlib import contextmanager
from datetime import datetime, timezone
import hashlib
from http.client import HTTPConnection
import json
import os
from pathlib import Path
import platform
import re
import socket
import sqlite3
import statistics
import subprocess
import sys
import tempfile
import time
from urllib.parse import urlencode

from sqlite_paths import checked_database


ROOT = Path(__file__).resolve().parents[2]
SYSTEM = 'http://snomed.info/sct'
REQUESTS = {
    'lookup': '/CodeSystem/$lookup?' + urlencode(dict(system=SYSTEM, code='22298006')),
    'subsumes': '/CodeSystem/$subsumes?' + urlencode(dict(
        system=SYSTEM, codeA='73211009', codeB='46635009')),
    'expand': '/ValueSet/$expand?' + urlencode(dict(
        url=SYSTEM + '?fhir_vs=ecl/<<73211009', count=100)),
}


def digest(path):
    with path.open('rb') as src:
        return hashlib.file_digest(src, 'sha256').hexdigest()


def dataset(db, binaries=(), output=None):
    db = checked_database(db, binaries, output)
    if Path(str(db) + '-wal').exists() and Path(str(db) + '-wal').stat().st_size:
        raise ValueError('Use a quiescent, checkpointed database copy')
    conn = sqlite3.connect(db.as_uri() + '?mode=ro', uri=True)
    try:
        concepts = conn.execute('SELECT count(*) FROM concepts').fetchone()[0]
        ids = {r[0] for r in conn.execute('''
            WITH RECURSIVE d(id) AS (SELECT ? UNION SELECT child_id
            FROM concept_isa JOIN d ON parent_id=d.id)
            SELECT c.id FROM concepts c JOIN d ON c.id=d.id WHERE c.active=1
        ''', ('73211009',))}
        if not {'46635009', '73211009'} <= ids:
            raise ValueError('Missing diabetes hierarchy')
        return concepts, ids
    finally:
        conn.close()


def validate(case, body, ids):
    if case in ('validate', 'member', 'non-member'):
        values = [p['valueBoolean'] for p in body['parameter'] if p['name'] == 'result']
        if (body['resourceType'] != 'Parameters' or len(values) != 1
                or values[0] is not (case != 'non-member')):
            raise ValueError(f'Incorrect {case} result')
        return values
    if case == 'expand':
        page = body['expansion']
        codes = [entry['code'] for entry in page['contains']]
        if (body['resourceType'] != 'ValueSet' or page['total'] != len(ids)
                or len(codes) != min(100, len(ids)) or len(set(codes)) != len(codes)
                or not set(codes) <= ids):
            raise ValueError('Wrong expansion total, size or members')
        return codes
    key, field, expected = ('display', 'valueString', 'Myocardial infarction') if case == 'lookup' else (
        'outcome', 'valueCode', 'subsumes')
    values = [p[field] for p in body['parameter'] if p['name'] == key]
    if body['resourceType'] != 'Parameters' or values != [expected]:
        raise ValueError(f'Incorrect {case} result')
    return values


@contextmanager
def server(binary, db, work, env):
    with socket.socket() as probe:
        probe.bind(('127.0.0.1', 0))
        port = probe.getsockname()[1]
    args = [binary, 'serve', '--db', db, '--host', '127.0.0.1', '--port', str(port)]
    help_text = subprocess.check_output([binary, 'serve', '--help'], cwd=work, env=env, timeout=10)
    pool = 8 if b'--pool-size' in help_text else None
    if pool:
        args.extend(['--pool-size', str(pool)])
    client = HTTPConnection('127.0.0.1', port, timeout=10)
    with subprocess.Popen(args, cwd=work, env=env, stdout=subprocess.DEVNULL) as proc:
        try:
            deadline = time.monotonic() + 15
            while proc.poll() is None and time.monotonic() < deadline:
                try:
                    client.connect()
                    break
                except ConnectionRefusedError:
                    time.sleep(0.05)
            else:
                raise RuntimeError(f'{binary.name}: failed to start')
            yield client, pool
        finally:
            client.close()
            proc.terminate()
            try:
                proc.wait(timeout=5)
            except subprocess.TimeoutExpired:
                proc.kill()


def sample(client, case, ids, signatures, count, warmup, requests=REQUESTS):
    elapsed, sizes = [], set()
    for i in range(-warmup, count):
        start = time.perf_counter_ns()
        client.request('GET', requests[case])
        response = client.getresponse()
        raw = response.read()
        ns = time.perf_counter_ns() - start
        if response.status != 200:
            raise ValueError(f'{case}: HTTP {response.status}')
        signature = validate(case, json.loads(raw), ids)
        if signature != signatures.setdefault(case, signature):
            raise ValueError(f'{case}: response changed between samples or releases')
        if i >= 0:
            elapsed.append(ns)
            sizes.add(len(raw))
    return dict(ns=elapsed, bytes=[min(sizes), max(sizes)])


def synthetic(binary, work, env):
    fixture, = (ROOT / 'tests/fixtures/rf2').glob('SnomedCT_*')
    db = work / 'synthetic.db'
    for cmd in [['ndjson', '--rf2', fixture, '--output', 'fixture.ndjson'],
                ['sqlite', '--ndjson', 'fixture.ndjson', '--output', db, '--transitive-closure']]:
        subprocess.run([binary, *cmd], cwd=work, env=env, check=True, timeout=60,
                       stdout=subprocess.DEVNULL)
    return db


def measure(args, work):
    env = {'HOME': str(work), 'SCT_DATA_HOME': str(work), 'PATH': os.environ['PATH']}
    binaries = [b.resolve(strict=True) for b in args.binary]
    if args.candidate:
        candidate, commit = args.candidate
        if not re.fullmatch(r'[0-9a-f]{40}', commit):
            raise ValueError('Supply the full Git commit of the unreleased build')
        binaries.append(Path(candidate).resolve(strict=True))
    db = args.db.resolve(strict=True) if args.db else synthetic(binaries[-1], work, env)
    concepts, ids = dataset(db, binaries, args.out)
    sha = digest(db)
    cpu = platform.processor()
    if Path('/proc/cpuinfo').exists():
        cpu = next((s.split(':', 1)[1].strip() for s in Path('/proc/cpuinfo').read_text().splitlines()
                    if s.startswith('model name')), cpu)
    results = []
    for index, binary in enumerate(binaries):
        version = subprocess.check_output([binary, '--version'], cwd=work, env=env,
                                          timeout=10, text=True).strip()
        result = dict(version=version, sha256=digest(binary), size=binary.stat().st_size, rounds=[])
        if args.candidate and index == len(binaries) - 1:
            if any(r['sha256'] == result['sha256'] for r in results):
                raise ValueError('Unreleased binary matches a release')
            result['commit'] = commit
        elif any(r['version'] == version for r in results):
            raise ValueError(f'Duplicate release: {version}')
        results.append(result)
    signatures = {}
    for n in range(args.rounds):
        pairs = list(zip(binaries, results))
        for binary, result in (reversed(pairs) if n % 2 else pairs):
            with server(binary, db, work, env) as (client, pool):
                result['pool'] = pool
                samples = {case: sample(client, case, ids, signatures, args.samples, args.warmup)
                           for case in REQUESTS}
                result['rounds'].append(samples)
                print(result.get('commit', result['version']), {k: round(statistics.median(v['ns']) / 1e6, 3)
                                          for k, v in samples.items()}, file=sys.stderr)
    if digest(db) != sha or dataset(db) != (concepts, ids):
        raise ValueError('Database changed during replay')
    return dict(schema='sct-history/1', measured=datetime.now(timezone.utc).isoformat(),
                dataset=args.dataset if args.db else 'synthetic', db_sha256=sha,
                concepts=concepts, expansion_total=len(ids), host=platform.platform(), cpu=cpu,
                python=platform.python_version(), requests=REQUESTS, warmup=args.warmup,
                samples=args.samples, rounds=args.rounds, releases=results)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('binary', nargs='+', type=Path, help='Executables in chronological order')
    parser.add_argument('--candidate', nargs=2, metavar=('BINARY', 'COMMIT'),
                        help='Append one unreleased build identified by its full commit SHA')
    parser.add_argument('--db', type=Path, help='Frozen SQLite copy; omit for synthetic RF2')
    parser.add_argument('--dataset', help='Public edition/version label for --db')
    parser.add_argument('--samples', type=int, default=100)
    parser.add_argument('--warmup', type=int, default=10)
    parser.add_argument('--rounds', type=int, default=3)
    parser.add_argument('--out', type=Path, required=True)
    args = parser.parse_args()
    if bool(args.db) != bool(args.dataset) or args.dataset == 'synthetic':
        parser.error('Specify --db and --dataset together; synthetic is reserved')
    if min(args.samples, args.warmup, args.rounds) < 1 or args.out.exists():
        parser.error('Use positive counts and a new output filename')
    with tempfile.TemporaryDirectory() as tmp:
        report = measure(args, Path(tmp))
    with args.out.open('x') as dest:
        json.dump(report, dest)
        dest.write('\n')
