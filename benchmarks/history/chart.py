#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
# SPDX-License-Identifier: AGPL-3.0-or-later
"""Render an SVG and a Markdown table from one replay, without external packages."""

import argparse
from html import escape
import json
import math
from pathlib import Path
import re
from statistics import median

from measure import REQUESTS


def summarise(report):
    if report['schema'] != 'sct-history/1' or report['requests'] != REQUESTS:
        raise ValueError('Incompatible measurement protocol')
    series = {case: [] for case in REQUESTS}
    versions = []
    for index, release in enumerate(report['releases']):
        version = release['version'].removeprefix('sct ')
        if not re.fullmatch(r'\d+\.\d+\.\d+', version):
            raise ValueError(f'Invalid version: {version}')
        if 'commit' in release:
            commit = release['commit']
            if (not re.fullmatch(r'[0-9a-f]{40}', commit) or index != len(report['releases']) - 1
                    or any(r['sha256'] == release['sha256'] for r in report['releases'][:index])):
                raise ValueError('Expected one distinct unreleased build at the end')
            version = 'dev ' + commit[:7]
        elif version in versions:
            raise ValueError(f'Expected a unique release version, got {version}')
        versions.append(version)
        rounds = release['rounds']
        if not rounds or len(rounds) != report['rounds']:
            raise ValueError('Missing rounds')
        for case in REQUESTS:
            samples = [sorted(r[case]['ns']) for r in rounds]
            if any(not s or len(s) != report['samples'] or s[0] <= 0 for s in samples):
                raise ValueError('Invalid samples')
            p50 = median(median(s) for s in samples)
            p95 = median(s[math.ceil(len(s) * .95) - 1] for s in samples)
            series[case].append((p50 / 1e6, p95 / 1e6))
    if not versions:
        raise ValueError('Empty series')
    return versions, series


def chart(report, versions, series):
    candidate = 'commit' in report['releases'][-1]
    width = max(960, 92 * len(versions) + 110)
    end = width - 68
    teal, orange, ink, muted = '#006967', '#b94a17', '#132f42', '#425d70'
    xs = [84 + (end - 84) * i / max(len(versions) - 1, 1) for i in range(len(versions))]
    # REUSE-IgnoreStart
    svg = ['<!-- SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd -->',
           '<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->',
           # REUSE-IgnoreEnd
           f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {width} 940" role="img">',
           '<title>sct serve latency across builds, in milliseconds</title>',
           '<rect width="100%" height="100%" fill="#f5f8fa"/>']

    def text(x, y, label, size=16, colour=muted, anchor='start', weight=400):
        svg.append(f'<text x="{x:.1f}" y="{y:.1f}" fill="{colour}" text-anchor="{anchor}" '
                   f'font-family="DejaVu Sans,sans-serif" font-size="{size}" '
                   f'font-weight="{weight}">{escape(label)}</text>')

    text(32, 45, 'sct serve   /   Latency over time', 30, ink, weight=700)
    text(32, 78, f'{report["dataset"]}   ·   1 client   ·   warm loopback HTTP   ·   lower is faster')
    text(end - 220, 45, '●  Median', 18, teal, weight=700)
    text(end - 85, 45, '◆  p95', 18, orange, weight=700)
    titles = ['Concept lookup', 'Subsumption', 'Value set expansion']
    for row, (title, samples) in enumerate(zip(titles, series.values())):
        top = 102 + row * 256
        base = top + 207
        ceiling = math.ceil(max(p95 for _, p95 in samples) * 2) / 2
        svg.append(f'<rect x="20" y="{top}" width="{width-40}" height="245" rx="12" fill="white"/>')
        if candidate:
            svg.append(f'<rect x="{end-46}" y="{top+49}" width="92" height="191" rx="8" fill="#e4f3f2"/>')
        text(40, top+33, title, 21, ink, weight=700)
        text(end, top+33, f'Median   {samples[0][0]:.3f} → {samples[-1][0]:.3f} ms',
             18, teal, 'end', 700)
        for i in range(5):
            y = base - 36 * i
            text(72, y+5, f'{ceiling*i/4:g}', 14, muted, 'end')
            svg.append(f'<path d="M84 {y}H{end}" stroke="#dbe4eb"/>')
        for x, version in zip(xs, versions):
            if version.startswith('dev '):
                text(x, base+25, 'Unreleased', 13, teal, 'middle', 700)
            else:
                text(x, base+25, version, 15, muted, 'middle')
        for index, colour in [(1, orange), (0, teal)]:
            points = [(x, base - pair[index] / ceiling * 144) for x, pair in zip(xs, samples)]
            path = ' '.join(f'{x:.1f},{y:.1f}' for x, y in points)
            dash = ' stroke-dasharray="7 5"' if index else ''
            svg.append(f'<polyline points="{path}" stroke="{colour}" stroke-width="3" fill="none"{dash}/>')
            for x, y in points:
                shape = '<path d="M0 -6L6 0 0 6 -6 0Z"/>' if index else '<circle r="5"/>'
                svg.append(f'<g transform="translate({x:.1f},{y:.1f})" fill="{colour}">{shape}</g>')
    text(32, 899, f'{report["rounds"]} rounds × {report["samples"]} requests per operation and build   ·   {report["warmup"]} warm-ups per round')
    text(32, 924, 'Milliseconds, independent scales   ·   Equal spacing by build   ·   ' + report['measured'][:10])
    if candidate:
        text(end, 924, 'Unreleased: ' + versions[-1][4:], 16, teal, 'end', 700)
    return '\n'.join(svg + ['</svg>', ''])


def table(versions, series):
    yield '| Build | Lookup | Subsumption | Expansion |'
    yield '|---|---:|---:|---:|'
    for i, v in enumerate(versions):
        if v.startswith('dev '):
            v = f'Unreleased `{v[4:]}`'
        cells = [f'{s[i][0]:.3f} / {s[i][1]:.3f}' for s in series.values()]
        yield f'| {v} | ' + ' | '.join(cells) + ' |'


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('report', type=Path)
    parser.add_argument('--svg', type=Path)
    args = parser.parse_args()
    report = json.loads(args.report.read_text())
    versions, series = summarise(report)
    if args.svg:
        if args.svg.is_file() and args.svg.samefile(args.report):
            parser.error('--svg would overwrite the source report')
        args.svg.write_text(chart(report, versions, series), encoding='utf-8')
    print(*table(versions, series), sep='\n')
