#!/usr/bin/env python3
"""Check the vendored conformance corpus (tests/conformance/) against its provenance.

Always: PROVENANCE lists exactly the vendored files with their sha256, and with a git record its commit equals
the commit the Cargo.toml `sdkgen` record pins.
Reference compare (vendored files byte-equal to the generator's corpus):
  OCI record   the `SDKGEN_CORPUS` directory of the recorded package's environment. An inherited `SDKGEN_CORPUS`
               is not read: `ocx exec -g lint` exports one, and it need not belong to the recorded digest.
  git record   $SDKGEN_SOURCE=<ocx checkout>, or a shallow fetch of the recorded repo, read at the commit
"""
from __future__ import annotations

import hashlib
import json
import os
import re
import subprocess
import sys
import tempfile
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
VENDORED = ROOT / "tests" / "conformance"
GIT_RE = re.compile(r"git\+(https://\S+?)@([0-9a-f]{40})")
OCI_RE = re.compile(r"([^\s@]+:[^\s@:/]+)@(sha256:[0-9a-f]{64})")
SHA_LINE = re.compile(r"([0-9a-f]{64})  (\S.*)")


class CheckError(Exception):
    pass


def provenance(vendored: Path) -> tuple[dict[str, str], dict[str, str]]:
    """Return (header key -> value, relative path -> sha256)."""
    path = vendored / "PROVENANCE"
    if not path.is_file():
        raise CheckError(f"{path}: missing")
    header: dict[str, str] = {}
    digests: dict[str, str] = {}
    for line in path.read_text(encoding="utf-8").splitlines():
        if m := SHA_LINE.fullmatch(line):
            digests[m[2]] = m[1]
        elif ": " in line:
            key, _, value = line.partition(": ")
            header.setdefault(key, value)
    return header, digests


def vendored_files(vendored: Path) -> dict[str, Path]:
    return {
        p.relative_to(vendored).as_posix(): p
        for p in vendored.rglob("*")
        if p.is_file() and p.name != "PROVENANCE"
    }


def sha256(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def check_self(vendored: Path, record: str) -> tuple[dict[str, str], dict[str, Path]]:
    header, digests = provenance(vendored)
    files = vendored_files(vendored)
    problems = [f"{name}: listed in PROVENANCE, not vendored" for name in sorted(digests.keys() - files.keys())]
    problems += [f"{name}: vendored, not listed in PROVENANCE" for name in sorted(files.keys() - digests.keys())]
    problems += [
        f"{name}: sha256 differs from PROVENANCE"
        for name in sorted(digests.keys() & files.keys())
        if sha256(files[name].read_bytes()) != digests[name]
    ]
    if m := GIT_RE.fullmatch(record):
        if header.get("commit") != m[2]:
            problems.append(f"PROVENANCE commit {header.get('commit')!r} differs from the Cargo.toml record {m[2]}")
    if problems:
        raise CheckError("\n".join(problems))
    return header, files


def reference_from_dir(directory: Path) -> dict[str, bytes]:
    if not directory.is_dir():
        raise CheckError(f"{directory}: not a directory")
    return {
        p.relative_to(directory).as_posix(): p.read_bytes()
        for p in directory.rglob("*")
        if p.is_file()
    }


def git(repo: Path, *args: str) -> bytes:
    result = subprocess.run(["git", "-C", str(repo), *args], capture_output=True)
    if result.returncode:
        raise CheckError(f"git {' '.join(args)}: {result.stderr.decode(errors='replace').strip()}")
    return result.stdout


def reference_from_commit(repo: Path, commit: str, source: str) -> dict[str, bytes]:
    names = git(repo, "ls-tree", "-r", "--name-only", commit, "--", source).decode().splitlines()
    return {name[len(source) + 1 :]: git(repo, "show", f"{commit}:{name}") for name in names}


def package_corpus(record: str) -> Path:
    """The `SDKGEN_CORPUS` directory in the environment of the package an OCI record names."""
    done = subprocess.run(["ocx", "--format", "json", "package", "env", record], capture_output=True, encoding="utf-8")
    if done.returncode:
        raise CheckError(f"ocx package env {record}: {done.stderr.strip()}")
    for item in json.loads(done.stdout)["items"]:
        if item["key"] == "SDKGEN_CORPUS":
            return Path(item["value"])
    raise CheckError(f"the environment of {record} has no SDKGEN_CORPUS")


def compare(files: dict[str, Path], reference: dict[str, bytes], where: str) -> None:
    ref = {k: v for k, v in reference.items() if k != "PROVENANCE"}
    problems = [f"{n}: in {where}, not vendored" for n in sorted(ref.keys() - files.keys())]
    problems += [f"{n}: vendored, not in {where}" for n in sorted(files.keys() - ref.keys())]
    problems += [
        f"{n}: differs from {where}"
        for n in sorted(files.keys() & ref.keys())
        if files[n].read_bytes() != ref[n]
    ]
    if problems:
        raise CheckError("\n".join(problems))


def main() -> int:
    manifest = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))
    record = manifest["package"]["metadata"]["ocx-sdk"]["sdkgen"]
    try:
        header, files = check_self(VENDORED, record)
        if OCI_RE.fullmatch(record):
            compare(files, reference_from_dir(package_corpus(record)), record)
        elif m := GIT_RE.fullmatch(record):
            source = header.get("source")
            if not source:
                raise CheckError("PROVENANCE has no source line")
            if checkout := os.environ.get("SDKGEN_SOURCE"):
                compare(files, reference_from_commit(Path(checkout), m[2], source), f"{checkout}@{m[2]}")
            else:
                with tempfile.TemporaryDirectory() as tmp:
                    git(Path(tmp), "init", "-q")
                    git(Path(tmp), "fetch", "-q", "--depth", "1", m[1], m[2])
                    compare(files, reference_from_commit(Path(tmp), m[2], source), f"{m[1]}@{m[2]}")
        else:
            raise CheckError(f"unrecognised sdkgen record {record!r}")
    except CheckError as error:
        print(f"corpus-check: {error}", file=sys.stderr)
        return 1
    print(f"corpus-check: {len(files)} vendored files match")
    return 0


if __name__ == "__main__":
    sys.exit(main())
