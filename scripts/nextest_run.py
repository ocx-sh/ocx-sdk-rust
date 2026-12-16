#!/usr/bin/env python3
"""Run `cargo nextest run` and put its JUnit file where CI reads it.

Usage: nextest_run.py LABEL PROFILE [nextest run arguments ...]

The run is `--locked --all-features --no-tests=fail`: a filter that selects nothing (a renamed test
binary, a misspelt expression) fails instead of passing silently. Nextest writes the report of a
profile to `target/nextest/<profile>/junit/<profile>.xml`; the file is copied to
`target/reports/junit/<label>.xml`, the one place the workflows read, so two runs of one profile
under different labels keep both reports. The exit code is nextest's.
"""
from __future__ import annotations

import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
REPORTS = Path("target") / "reports" / "junit"


def nextest() -> str:
    """The path of the pinned cargo-nextest; CI puts only the default tool group on PATH.

    Only the path comes from `ocx exec`: tests started under it would see its `OCX_*` variables, not the caller's.
    """
    find = "import shutil; print(shutil.which('cargo-nextest') or '')"
    cmd = ["ocx", "exec", "-g", "test", "cargo-nextest", "--", sys.executable, "-c", find]
    path = subprocess.run(cmd, cwd=ROOT, stdout=subprocess.PIPE, text=True, check=True).stdout.strip()
    if not path:
        raise SystemExit("nextest_run: the test group of ocx.toml has no cargo-nextest binary")
    return path


def command(binary: str, profile: str, extra: list[str]) -> list[str]:
    return [binary, "nextest", "run", "--locked", "--all-features", "--profile", profile, "--no-tests=fail", *extra]


def copy_report(root: Path, label: str, profile: str) -> Path | None:
    """Copy the profile's JUnit file to `<label>.xml`; None when the run wrote none."""
    source = root / "target" / "nextest" / profile / "junit" / f"{profile}.xml"
    if not source.is_file():
        return None
    dest = root / REPORTS / f"{label}.xml"
    dest.parent.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(source, dest)
    return dest


def run(label: str, profile: str, extra: list[str], root: Path = ROOT, env: dict | None = None) -> int:
    source = root / "target" / "nextest" / profile / "junit" / f"{profile}.xml"
    source.unlink(missing_ok=True)  # a stale report of an earlier run must not pass for this one
    code = subprocess.run(command(nextest(), profile, extra), cwd=root, env=env).returncode
    if copy_report(root, label, profile) is None:
        print(f"nextest_run: no JUnit report for profile {profile} (nextest exit {code})", file=sys.stderr)
    return code


def main(argv: list[str]) -> int:
    if len(argv) < 2:
        print(__doc__, file=sys.stderr)
        return 2
    return run(argv[0], argv[1], argv[2:])


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
