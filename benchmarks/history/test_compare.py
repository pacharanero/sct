# SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
# SPDX-License-Identifier: AGPL-3.0-or-later
import unittest

from compare import BLOCKS, SAMPLES, order, summarise
from measure import validate


class PairedGuard(unittest.TestCase):
    def windows(self, factor):
        # Baseline drift cancels within blocks. Only candidate tail latency changes.
        rows = []
        for i in range(BLOCKS):
            for target in order(i):
                times = [100 * (i + 1)] * SAMPLES
                if target == 'candidate':
                    times[-12:] = [times[-1] * factor] * 12
                rows.append(dict(target=target, ns=times))
        return rows

    def test_isolates_tail_regression(self):
        rows = self.windows(1.15)
        self.assertFalse(summarise(rows, .5)['slower'])
        self.assertAlmostEqual(summarise(rows, .95)['ratio'], 1.15)
        self.assertTrue(summarise(rows, .95)['slower'])
        self.assertFalse(summarise(self.windows(1.02), .95)['slower'])
        rows[1]['ns'][-12:] = [1000] * 12
        self.assertFalse(summarise(rows, .95)['slower'])

    def test_rejects_incomplete_or_mislabelled_pairs(self):
        rows = self.windows(1)
        with self.assertRaises(ValueError):
            summarise(rows[:-1], .5)
        rows[0]['target'] = 'candidate'
        with self.assertRaises(ValueError):
            summarise(rows, .5)

    def test_never_times_wrong_or_ambiguous_validation(self):
        for case, value in [('member', False), ('non-member', True), ('validate', 1)]:
            with self.assertRaises(ValueError):
                validate(case, dict(resourceType='Parameters', parameter=[
                    dict(name='result', valueBoolean=value)]), set())
