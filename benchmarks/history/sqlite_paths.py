# SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
# SPDX-License-Identifier: AGPL-3.0-or-later
"""Protect benchmark inputs before SQLite can initialise shared memory."""

from pathlib import Path
import stat
import sys
import unicodedata


def _destination_key(path):
    # SQLite may create a journal after the check. Without a file identity,
    # reserve equivalent spellings on commonly case-insensitive platforms.
    if sys.platform in ('darwin', 'win32'):
        return unicodedata.normalize('NFD', str(path)).casefold()
    return str(path)


def checked_database(db, inputs=(), output=None):
    db = db.resolve(strict=True)
    # Minimum non-empty sizes, as in src/sqlite_paths.rs.
    journals = {Path(str(db) + suffix): size
                for suffix, size in [('-shm', 32768), ('-wal', 32), ('-journal', 28)]}
    if output is not None:
        target = _destination_key(output.resolve())
        if any(target == _destination_key(p) for p in journals) or (
                output.is_file() and output.samefile(db)):
            raise ValueError(f'output {output} would overwrite the database or a SQLite sidecar')
    for path, minimum in journals.items():
        try:
            info = path.lstat()
        except FileNotFoundError:
            continue
        if output is not None and output.is_file() and output.samefile(path):
            raise ValueError(f'output {output} would overwrite SQLite sidecar {path}')
        if not stat.S_ISREG(info.st_mode) or info.st_nlink > 1:
            raise ValueError(f'refusing linked or non-regular SQLite sidecar {path}')
        for source in inputs:
            if source.is_file() and source.samefile(path):
                raise ValueError(f'SQLite sidecar {path} would overwrite input {source}')
        if 0 < info.st_size < minimum:
            raise ValueError(f'refusing undersized SQLite sidecar {path}')
    return db


if __name__ == '__main__':
    # bench.sh also needs the absolute name to keep sqlite3 from interpreting
    # filenames starting with "file:" as URIs, or "-" as options.
    _, database, report, *sources = sys.argv
    try:
        db = checked_database(Path(database), [Path(p) for p in sources],
                              Path(report) if report else None)
        # Command substitution strips trailing newlines from the checked path.
        if str(db).endswith('\n'):
            raise ValueError('database path ends with a newline')
        print(db)
    except (ValueError, OSError) as error:
        sys.exit(f'error: {error}')
