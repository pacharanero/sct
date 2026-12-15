# SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
# SPDX-License-Identifier: AGPL-3.0-or-later

import json
from pathlib import Path
import unittest
from xml.etree import ElementTree

from chart import chart, summarise, table
from measure import ROOT, validate


class HistoryTests(unittest.TestCase):
    def setUp(self):
        path = Path(__file__).with_name('uk-42-5-2026-12-14.json')
        self.report = json.loads(path.read_text())

    def test_views_match_raw_evidence(self):
        versions, series = summarise(self.report)
        svg = chart(self.report, versions, series)
        self.assertEqual(svg, (ROOT / 'docs/assets/release-latency.svg').read_text())
        self.assertIn('\n'.join(table(versions, series)), (ROOT / 'docs/benchmarks.md').read_text())

    def test_incomplete_round_cannot_be_plotted(self):
        self.report['releases'][0]['rounds'][0]['lookup']['ns'].pop()
        with self.assertRaises(ValueError):
            summarise(self.report)

    def test_unreleased_build_does_not_masquerade_as_a_release(self):
        versions, series = summarise(self.report)
        releases = self.report['releases']
        self.assertEqual(releases[-2]['version'], releases[-1]['version'])
        self.assertIn('Unreleased', list(table(versions, series))[-1])
        self.assertIn(releases[-1]['commit'][:7], chart(self.report, versions, series))
        releases[-1]['sha256'] = releases[-2]['sha256']
        with self.assertRaises(ValueError):
            summarise(self.report)
        del releases[-1]['commit']
        with self.assertRaises(ValueError):
            summarise(self.report)

    def test_release_only_replay_still_renders(self):
        archived = Path(__file__).with_name('uk-42-5-2026-12-12.json')
        report = json.loads(archived.read_text())
        self.assertNotIn('Unreleased', chart(report, *summarise(report)))

    def test_percentiles_and_escaping(self):
        self.report.update(dataset='A & B <script/>', samples=20)
        for release in self.report['releases']:
            for r in release['rounds']:
                for case in r.values():
                    case['ns'] = list(range(1_000_000, 21_000_000, 1_000_000))
        versions, series = summarise(self.report)
        self.assertEqual(series['lookup'][0], (10.5, 19.0))
        svg = chart(self.report, versions, series)
        self.assertIn('A &amp; B &lt;script/&gt;', svg)
        ElementTree.fromstring(svg)

    def test_reject_broader_or_duplicate_expansions(self):
        for total, codes in [(24, ['73211009', '46635009']), (2, ['73211009'] * 2),
                             (2, ['73211009', '22298006'])]:
            page = dict(total=total, contains=[dict(code=c) for c in codes])
            with self.assertRaises(ValueError):
                validate('expand', dict(resourceType='ValueSet', expansion=page),
                         {'73211009', '46635009'})
