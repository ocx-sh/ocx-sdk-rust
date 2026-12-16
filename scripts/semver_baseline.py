#!/usr/bin/env python3
"""Print the baseline revision for `cargo semver-checks`.

Rule: the newest `vX.Y.Z` tag merged into HEAD that does not point at HEAD itself; with no such tag,
the first commit on `origin/main` whose tree has `Cargo.toml`, unless that commit is HEAD or `origin/main`
has none; otherwise nothing is printed (the caller skips loudly). Newest means the highest version, not
the latest commit. A release tag is `vX.Y.Z` (no pre-release part). Exits 0 whether or not a revision is
printed; exits 2 when git fails.
"""
from __future__ import annotations

import re
import subprocess
import sys
from pathlib import Path

RELEASE = re.compile(r"^v(\d+)\.(\d+)\.(\d+)$")


def git(root: Path, *args: str) -> subprocess.CompletedProcess:
    return subprocess.run(["git", *args], cwd=root, capture_output=True, text=True)


def newest_release(root: Path, rev: str = "HEAD") -> str | None:
    """The highest `vX.Y.Z` tag merged into `rev` whose commit is not `rev` itself."""
    done = git(root, "tag", "--merged", rev, "--list", "v*")
    if done.returncode != 0:
        raise RuntimeError(done.stderr.strip() or "git tag failed")
    head = git(root, "rev-parse", "--verify", f"{rev}^{{commit}}").stdout.strip()
    versions = []
    for tag in done.stdout.split():
        if (m := RELEASE.match(tag)) and git(root, "rev-parse", "--verify", f"{tag}^{{commit}}").stdout.strip() != head:
            versions.append((tuple(map(int, m.groups())), tag))
    return max(versions)[1] if versions else None


def first_crate_commit(root: Path, main: str = "origin/main", rev: str = "HEAD") -> str | None:
    """The first commit on `main` whose tree has `Cargo.toml`; None when there is none or it is `rev`."""
    if git(root, "rev-parse", "--verify", "--quiet", f"{main}^{{commit}}").returncode != 0:
        return None
    listing = git(root, "rev-list", "--reverse", "--first-parent", main)
    if listing.returncode != 0:
        raise RuntimeError(listing.stderr.strip() or "git rev-list failed")
    head = git(root, "rev-parse", "--verify", f"{rev}^{{commit}}").stdout.strip()
    for commit in listing.stdout.split():
        if git(root, "cat-file", "-e", f"{commit}:Cargo.toml").returncode == 0:
            return None if commit == head else commit
    return None


def baseline(root: Path, main: str = "origin/main", rev: str = "HEAD") -> str | None:
    return newest_release(root, rev) or first_crate_commit(root, main, rev)


def main(argv: list[str]) -> int:
    try:
        tag = baseline(Path(argv[0]) if argv else Path(__file__).resolve().parents[1])
    except RuntimeError as error:
        print(f"semver_baseline: {error}", file=sys.stderr)
        return 2
    if tag:
        print(tag)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
