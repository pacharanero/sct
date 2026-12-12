#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
# SPDX-License-Identifier: AGPL-3.0-or-later
"""Fetch official Linux x86-64 sct binaries for a local replay. Never run them here."""

import argparse
import hashlib
import io
import json
from pathlib import Path
import re
import subprocess
import tarfile


def fetch(tag, dest):
    if not re.fullmatch(r'v[0-9]+\.[0-9]+\.[0-9]+', tag):
        raise ValueError(f'Expected vMAJOR.MINOR.PATCH: {tag}')
    name = 'sct-linux-x86_64.tar.gz'
    repo = 'pacharanero/sct'
    assets = json.loads(subprocess.check_output([
        'gh', 'release', 'view', tag, '-R', repo, '--json', 'assets']))['assets']
    asset, = [a for a in assets if a['name'] == name]
    data = subprocess.check_output([
        'gh', 'release', 'download', tag, '-R', repo, '-p', name, '-O', '-'])
    if asset['digest'] != 'sha256:' + hashlib.sha256(data).hexdigest():
        raise ValueError(f'{tag}: release digest mismatch')
    with tarfile.open(fileobj=io.BytesIO(data), mode='r:gz') as archive:
        member, = [m for m in archive if m.isfile() and m.name in ('sct', './sct')]
        binary = archive.extractfile(member).read()
    path = dest / tag
    with path.open('xb') as out:
        out.write(binary)
    path.chmod(0o700)
    print(path, flush=True)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('dest', type=Path)
    parser.add_argument('tags', nargs='+')
    args = parser.parse_args()
    args.dest.mkdir(exist_ok=True, parents=True)
    for tag in args.tags:
        fetch(tag, args.dest)
