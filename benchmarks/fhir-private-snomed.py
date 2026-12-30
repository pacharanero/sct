#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
# SPDX-License-Identifier: AGPL-3.0-or-later

"""Offline, opt-in gate for the licensed test edition. Never run on hosted CI."""

import argparse
from collections import Counter
from hashlib import file_digest
import json
import os
from pathlib import Path
import socket
import sqlite3
import subprocess
import tarfile
import tempfile
from urllib.request import build_opener, ProxyHandler, Request

from history.sqlite_paths import checked_database


ROOT = Path(__file__).resolve().parents[1]
FIXTURES = ROOT / 'benchmarks/fixtures/fhir-validator-ci'
EDITION = 'http://snomed.info/xsct/31000003106/version/20250909'
PACKAGE = 'hl7.fhir.uv.tx-ecosystem#1.9.3'
PACKAGE_HASH = '96cf8c08be93600c8824767474d73773729d1d60c016b76af5dcc915f52d9c42'
TESTS_HASH = '74b6f00dc437d03012e4363950118ca9cff41a785d7f002272e4198aa935c887'


def require(ok, reason):
    if not ok:
        raise SystemExit(reason)


def digest(path):
    with path.open('rb') as stream:
        return file_digest(stream, 'sha256').hexdigest()


def prepare(cache, suite, home):
    def unpack(archive, coordinate):
        with tarfile.open(archive) as package:
            package.extractall(home / '.fhir/packages' / coordinate, filter='data')

    jar = None
    for line in (FIXTURES / 'downloads.tsv').read_text().splitlines():
        if not line or line.startswith('#'):
            continue
        kind, coordinate, name, _, expected = line.split('\t')
        archive = cache / name
        require(digest(archive) == expected, f'Checksum mismatch: {name}')
        if kind == 'jar':
            jar = archive
        else:
            unpack(archive, coordinate)
    require(jar and digest(suite) == PACKAGE_HASH, 'Missing validator or wrong suite archive')
    unpack(suite, PACKAGE)
    tests = home / '.fhir/packages' / PACKAGE / 'package/tests'
    manifest = tests / 'test-cases.json'
    require(digest(manifest) == TESTS_HASH, 'Wrong test manifest')
    groups = json.loads(manifest.read_text())['suites']
    cases = [t for g in groups if g['name'] == 'sct-ecl' for t in g['tests']]
    names = Counter('sct-ecl/' + t['name'] for t in cases)
    require(len(names) == 103 and len(cases) == 103, 'Unexpected sct-ecl case list')
    return jar, tests, names


def verify(report, expected):
    require(report['status'] == 'completed' and report['result'] == 'pass', 'Suite did not pass')
    require(Counter(t['name'] for t in report['test']) == expected, 'Missing, extra or repeated case')
    for test in report['test']:
        require(len(test['action']) == 1 and test['action'][0]['operation']['result'] == 'pass',
                'Missing, skipped or unsuccessful action')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--db', required=True, type=Path)
    parser.add_argument('--suite', required=True, type=Path)
    parser.add_argument('--cache', type=Path, default=Path.home() / '.cache/sct/fhir-validator')
    parser.add_argument('--binary', type=Path, default=ROOT / 'target/debug/sct')
    args = parser.parse_args()
    os.umask(0o077)
    private = ROOT / '.private'
    db = args.db.resolve(strict=True)
    require(not os.getenv('CI') and not private.is_symlink() and db.is_relative_to(private),
            'Use an authorised workstation and a database under .private/')
    checked_database(db, [args.binary, args.suite, *args.cache.iterdir()])
    with sqlite3.connect(db.as_uri() + '?mode=ro', uri=True) as conn:
        row = conn.execute("SELECT value FROM metadata WHERE key='release_id'").fetchone()
        require(row == (EDITION,), 'Wrong edition')
        counts = conn.execute('''SELECT COUNT(*), SUM(active),
            (SELECT COUNT(*) FROM concept_history), (SELECT COUNT(*) FROM refset_members)
            FROM concepts''').fetchone()
        require(counts == (2238, 2234, 29, 29), 'Unexpected database contents')
    run = Path(tempfile.mkdtemp(prefix='sct-ecl-', dir=private))
    home, out = run / 'home', run / 'output'
    out.mkdir()
    jar, tests, expected = prepare(args.cache.resolve(), args.suite, home)
    exe = args.binary.resolve(strict=True)
    env = dict(os.environ, HOME=str(home), SCT_DATA_HOME=str(home), TMPDIR=str(run))
    options = ['--include-inactive-by-default', '--snomed-page-size', '1000',
               '--max-snomed-page-size', '3000']
    revision = subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=ROOT, text=True).strip()
    manifest = dict(commit=revision, binary=digest(exe), database=digest(db), edition=EDITION,
                    runner=digest(jar), package=PACKAGE_HASH, options=options, passed=False)
    record = run / 'run-manifest.json'
    record.write_text(json.dumps(manifest, indent=2))
    print(f'Private evidence: .private/{run.name}', flush=True)
    with socket.socket() as listener:
        listener.bind(('127.0.0.1', 0))
        port = str(listener.getsockname()[1])
    base = f'http://127.0.0.1:{port}/fhir'
    settings = run / 'settings.json'
    settings.write_text(json.dumps({'servers': [dict(url=base, type='fhir', allowHttp=True,
                                                       allowPrivateNetwork=True)]}))
    with (run / 'serve.log').open('wb') as log:
        server = subprocess.Popen([exe, 'serve', '--db', db, '--host', '127.0.0.1', '--port',
                                   port, '--fhir-base', '/fhir', *options], cwd=run, env=env,
                                  stdout=log, stderr=subprocess.PIPE)
        try:
            for line in server.stderr:
                log.write(line)
                if f'127.0.0.1:{port}'.encode() in line:
                    break
            require(server.poll() is None, 'Server startup failed')
            body = (tests / 'sct/expand-count-all-request.json').read_bytes()
            request = Request(base + '/ValueSet/$expand', body, {'Content-Type': 'application/fhir+json'})
            with build_opener(ProxyHandler({})).open(request, timeout=15) as response:
                require(json.load(response)['expansion']['total'] == 2238, 'Count preflight failed')
            with (run / 'runner.log').open('w') as runner_log:
                result = subprocess.run([
                    'java', '-Xmx2g', f'-Duser.home={home}', f'-Djava.io.tmpdir={run}',
                    '-Dhttp.proxyHost=127.0.0.1', '-Dhttps.proxyHost=127.0.0.1',
                    '-Dhttp.proxyPort=1', '-Dhttps.proxyPort=1', '-Dhttp.nonProxyHosts=127.0.0.1|localhost',
                    '-jar', jar, 'txTests', '-tx', base, '-test-version', '1.9.3', '-mode', 'snomed',
                    '-suite', 'sct-ecl', '-output', out, '-fhir-settings', settings,
                ], cwd=run, env=env, stdout=runner_log, stderr=subprocess.STDOUT, timeout=180)
            require(result.returncode == 0, 'Official SNOMED runner failed; inspect private evidence')
            verify(json.loads((out / 'report.json').read_text()), expected)
        finally:
            server.terminate()
            server.wait(timeout=10)
    manifest['passed'] = True
    record.write_text(json.dumps(manifest, indent=2))
    print('Private sct-ecl gate passed: 103/103')


if __name__ == '__main__':
    main()
