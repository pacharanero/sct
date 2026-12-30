# SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
# SPDX-License-Identifier: AGPL-3.0-or-later
"""Exercise benchmark writers in throwaway directories, without a live server."""

import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

from sqlite_paths import checked_database


BENCH = Path(__file__).resolve().parents[1]


class OutputTests(unittest.TestCase):
    def setUp(self):
        work = tempfile.TemporaryDirectory()
        self.addCleanup(work.cleanup)
        self.work = Path(work.name)

    def aliases(self, source):
        hard = self.work / 'hardlink'
        os.link(source, hard)
        yield source
        yield hard
        if os.name == 'posix':
            link = self.work / 'symlink'
            link.symlink_to(source)
            yield link

    def test_chart_preserves_the_measurements(self):
        source = self.work / 'report.json'
        shutil.copyfile(BENCH / 'history/uk-42-5-2026-12-14.json', source)
        before = source.read_bytes()
        for output in self.aliases(source):
            result = subprocess.run([sys.executable, BENCH / 'history/chart.py', source,
                                     '--svg', output], capture_output=True, timeout=10)
            self.assertIn(b'would overwrite', result.stderr)
            self.assertNotEqual(result.returncode, 0)
            self.assertEqual(output.read_bytes(), before)

    def test_sqlite_cannot_use_another_input_as_shared_memory(self):
        db = self.work / 'fixture.db'
        db.write_bytes(b'database')
        shm = self.work / 'fixture.db-shm'
        with self.assertRaisesRegex(ValueError, 'would overwrite'):
            checked_database(db, output=shm)
        shm.write_bytes(bytes(32768))
        with self.assertRaisesRegex(ValueError, 'would overwrite'):
            checked_database(db, [shm])
        os.link(shm, self.work / 'other')
        with self.assertRaisesRegex(ValueError, 'would overwrite'):
            checked_database(db, output=self.work / 'other')
        with self.assertRaisesRegex(ValueError, 'linked'):
            checked_database(db)

    def test_future_journal_names_on_case_insensitive_volumes(self):
        db = self.work / 'édition.db'
        db.write_bytes(b'database')
        for platform in ('darwin', 'win32'):
            with patch.object(sys, 'platform', platform), self.assertRaisesRegex(
                    ValueError, 'would overwrite'):
                checked_database(db, output=self.work / 'E\u0301DITION.DB-WAL')


@unittest.skipUnless(os.name == 'posix', 'Bash scripts')
class ScriptTests(unittest.TestCase):
    def setUp(self):
        work = tempfile.TemporaryDirectory()
        self.addCleanup(work.cleanup)
        self.work = Path(work.name)
        self.env = dict(HOME=work.name, TMPDIR=work.name, PATH=f'{work.name}:{os.environ["PATH"]}')
        # Stop before any real network call, build or profiler invocation.
        for tool in ['curl', 'java', 'jq', 'sqlite3', 'valgrind', 'cargo', 'perf', 'flamegraph']:
            stub = self.work / tool
            stub.write_text('#!/bin/sh\nexit ' + ('0' if tool == 'cargo' else '1') + '\n')
            stub.chmod(0o755)
        subprocess.run(['git', 'init', '-q'], cwd=self.work, env=self.env, check=True)

    def script(self, name, *args, **env):
        return subprocess.run([BENCH / name, *args], cwd=self.work, env={**self.env, **env},
                              capture_output=True, timeout=10)

    def test_report_cannot_replace_database_or_future_journal(self):
        db = self.work / 'db with spaces'
        db.write_bytes(b'database')
        hard = self.work / 'report'
        os.link(db, hard)
        for output in [db, hard, Path(str(db) + '-wal')]:
            result = self.script('bench.sh', '--db', db, '--output', output)
            self.assertIn(b'would overwrite', result.stderr)
            self.assertNotEqual(result.returncode, 0)
        self.assertEqual(db.read_bytes(), b'database')

    def test_fhir_mode_cannot_bypass_journal_checks_for_an_explicit_database(self):
        db = self.work / 'release.db'
        db.write_bytes(b'database')
        wal = self.work / 'release.db-wal'
        wal.write_bytes(b'live WAL')
        for flag in ['--db', '--sct-sqlite']:
            result = self.script('bench.sh', flag, db, '--sct-fhir', 'http://localhost:1',
                                 '--output', wal)
            self.assertNotEqual(result.returncode, 0)
            self.assertIn(b'choose either', result.stderr)
            self.assertEqual(wal.read_bytes(), b'live WAL')

    def test_conformance_preserves_fixture_even_on_failure(self):
        fixture = self.work / 'lookup.tsv'
        fixture.write_text('# fixture\n')
        link = self.work / 'result.jsonl'
        link.symlink_to(fixture)
        result = self.script('conformance.sh', '--server', 'http://localhost:1',
                             '--fixtures', self.work, '--output', link)
        self.assertIn(b'would overwrite', result.stderr)
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual(fixture.read_text(), '# fixture\n')

    def test_validator_does_not_clean_the_chosen_directory(self):
        fixtures = self.work / 'benchmarks/fixtures/fhir-validator-ci'
        shutil.copytree(BENCH / 'fixtures/fhir-validator-ci', fixtures)
        manifest = fixtures / 'downloads.tsv'
        before = manifest.read_bytes()
        cache = self.work / 'downloads'
        cache.mkdir()
        partial = cache / 'validator_cli-6.10.4.jar.part'
        partial.write_bytes(b'other download')
        result = self.script('fhir-validator-ci.sh', SCT_BIN=str(self.work / 'cargo'),
                             FHIR_VALIDATOR_OUTPUT_DIR=str(fixtures),
                             FHIR_VALIDATOR_DOWNLOAD_CACHE=str(cache))
        self.assertNotEqual(result.returncode, 0)
        self.assertIn(b'preparing checksum-pinned', result.stdout)
        self.assertEqual(manifest.read_bytes(), before)
        self.assertEqual(partial.read_bytes(), b'other download')
        self.assertEqual(list(cache.iterdir()), [partial])

    def test_profile_log_cannot_truncate_its_database(self):
        profiles = self.work / 'benchmarks/profiles'
        profiles.mkdir(parents=True)
        db = profiles / 'lookup-22298006.vglog'
        db.write_bytes(b'database')
        result = self.script('profile.sh', 'lookup 22298006', '--db', db)
        self.assertIn(b'profiling:', result.stdout)
        self.assertEqual(db.read_bytes(), b'database')

    def test_sampling_profiler_isolates_perf_data_too(self):
        db = self.work / 'perf.data'
        db.write_bytes(b'database')
        for name, body in {
            'cat': 'echo 0',  # perf_event_paranoid
            'perf': 'test "$1" = record && test "$7" = -o && echo samples > "$8"',
            'flamegraph': 'test "$1" = --perfdata && test -s "$2" && echo svg > "$4"',
        }.items():
            stub = self.work / name
            stub.write_text('#!/bin/sh\n' + body + '\n')
            stub.chmod(0o755)
        result = self.script('profile.sh', 'lookup 22298006', '--db', db)
        self.assertEqual(result.returncode, 0, result.stderr)
        run, = (self.work / 'benchmarks/profiles').glob('run-*')
        self.assertEqual((run / 'perf.data').read_text(), 'samples\n')
        self.assertEqual((run / 'lookup-22298006.svg').read_text(), 'svg\n')
        self.assertEqual(db.read_bytes(), b'database')
