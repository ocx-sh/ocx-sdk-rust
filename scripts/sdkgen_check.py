#!/usr/bin/env python3
"""Regenerate src/generated/ from the generator the Cargo.toml record names and diff it against the committed tree.

The record is `[package.metadata.ocx-sdk] sdkgen`, in one of two forms:
  git+<repo url>@<40-hex sha>                  built with `cargo install --git`
  <ref>:<tag>@sha256:<64-hex>                  run with `ocx package exec`; the digest names the image index, and the
                                               platform digests in it must equal those of the ocx.lock entry
`SDKGEN_SOURCE=<checkout of ocx>` overrides the record and builds the generator from that checkout.
"""
from __future__ import annotations

import argparse
import filecmp
import json
import os
import re
import subprocess
import sys
import tempfile
import tomllib
from collections.abc import Callable, Mapping
from dataclasses import dataclass
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
GENERATED = ROOT / "src" / "generated"
INSTALL_ROOT = ROOT / "target" / "sdkgen"
GIT_RE = re.compile(r"git\+(https://\S+?)@([0-9a-f]{40})")
OCI_RE = re.compile(r"([^\s@]+:[^\s@:/]+)@(sha256:[0-9a-f]{64})")

Runner = Callable[..., None]


class CheckError(Exception):
    pass


@dataclass(frozen=True)
class GitRecord:
    repo: str
    sha: str


@dataclass(frozen=True)
class OciRecord:
    ref: str
    digest: str


def parse_record(text: str) -> GitRecord | OciRecord:
    if text.startswith("git+"):
        if m := GIT_RE.fullmatch(text):
            return GitRecord(m[1], m[2])
        raise CheckError(f"sdkgen record {text!r}: git form needs `git+<https url>@<40 lowercase hex sha>`")
    if m := OCI_RE.fullmatch(text):
        return OciRecord(m[1], m[2])
    raise CheckError(f"sdkgen record {text!r}: expected a git+ record or `<ref>:<tag>@sha256:<64 hex>`")


def index_digests(record: OciRecord) -> set[str]:
    """The platform manifest digests of the image index the record pins."""
    cmd = ["ocx", "--format", "json", "package", "inspect", f"{record.ref}@{record.digest}"]
    done = subprocess.run(cmd, capture_output=True, encoding="utf-8")
    if done.returncode:
        raise CheckError(f"ocx package inspect {record.ref}: {done.stderr.strip()}")
    return {c["digest"] for c in json.loads(done.stdout)["packages"][0].get("candidates") or []}


def check_lock(record: OciRecord, lock_text: str, published: set[str]) -> None:
    """The index the record pins must hold exactly the platform digests ocx.lock has for the same declared ref."""
    for tool in tomllib.loads(lock_text).get("tool", []):
        if tool.get("declared") == record.ref:
            if published and published == set(tool.get("platforms", {}).values()):
                return
            raise CheckError(f"the platforms of sdkgen index {record.digest} are not the ocx.lock entry for {record.ref}")
    raise CheckError(f"ocx.lock has no entry for {record.ref}")


def run(cmd: list[str], cwd: Path | None = None) -> None:
    try:
        subprocess.run(cmd, cwd=cwd, check=True)
    except (OSError, subprocess.CalledProcessError) as error:
        raise CheckError(f"{' '.join(cmd[:3])} failed: {error}") from error


def generate(record_text: str, out: Path, env: Mapping[str, str], runner: Runner, lock_text: str) -> None:
    """Write the generator output into `out` from the source the record (or SDKGEN_SOURCE) names."""
    out_args = ["--lang", "rust", "--out", str(out)]
    if source := env.get("SDKGEN_SOURCE"):
        runner(["cargo", "run", "--locked", "-p", "ocx_sdkgen", "--", *out_args], cwd=Path(source))
        return
    record = parse_record(record_text)
    if isinstance(record, GitRecord):
        runner(["cargo", "install", "--git", record.repo, "--rev", record.sha, "--locked", "--root", str(INSTALL_ROOT), "ocx_sdkgen"])
        runner([str(INSTALL_ROOT / "bin" / "ocx-sdkgen"), *out_args])
    else:
        check_lock(record, lock_text, index_digests(record))
        runner(["ocx", "package", "exec", f"{record.ref}@{record.digest}", "--", "ocx-sdkgen", *out_args])


def diff_trees(expected: Path, committed: Path) -> list[str]:
    """One line per file that differs, is missing from `committed`, or is extra in it."""
    def files(base: Path) -> set[str]:
        return {p.relative_to(base).as_posix() for p in base.rglob("*") if p.is_file()} if base.is_dir() else set()

    want, have = files(expected), files(committed)
    problems = [f"missing: {f}" for f in sorted(want - have)] + [f"extra: {f}" for f in sorted(have - want)]
    problems += [f"differs: {f}" for f in sorted(want & have) if not filecmp.cmp(expected / f, committed / f, shallow=False)]
    return sorted(problems, key=lambda line: line.split(": ", 1)[1])


def read_inputs() -> tuple[str, str]:
    manifest = tomllib.loads((ROOT / "Cargo.toml").read_text())
    try:
        record = manifest["package"]["metadata"]["ocx-sdk"]["sdkgen"]
    except KeyError as error:
        raise CheckError("Cargo.toml has no [package.metadata.ocx-sdk] sdkgen record") from error
    lock = ROOT / "ocx.lock"
    return record, lock.read_text() if lock.exists() else ""


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("command", choices=["generate", "check"])
    command = parser.parse_args(argv).command
    try:
        record, lock_text = read_inputs()
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp) / "generated"
            generate(record, out, os.environ, run, lock_text)
            if command == "generate":
                import shutil

                shutil.rmtree(GENERATED, ignore_errors=True)
                shutil.copytree(out, GENERATED)
                return 0
            problems = diff_trees(out, GENERATED)
    except CheckError as error:
        print(f"sdkgen: {error}", file=sys.stderr)
        return 1
    for line in problems:
        print(f"sdkgen: src/generated/{line.split(': ', 1)[1]} {line.split(': ', 1)[0]}", file=sys.stderr)
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
