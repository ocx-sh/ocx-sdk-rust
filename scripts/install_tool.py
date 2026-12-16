#!/usr/bin/env python3
"""Install pinned cargo-semver-checks and cargo-shear archives into target/tools/.

A tool whose binary already reports the pinned version is left alone; a missing or differently
versioned one is downloaded again and replaced, so the task is a no-op on a warm directory.

Neither tool is an ocx package. Each archive is fetched over https and its sha256 is checked
against the pin below before a byte is extracted (GHA-PIN-05). Only the one binary member is read.
"""
from __future__ import annotations

import argparse
import hashlib
import io
import platform
import re
import stat
import subprocess
import sys
import tarfile
import urllib.request
from pathlib import Path

# Each pin: version, then per host key the release archive name and its sha256 (the digest GitHub shows
# for the release asset). Bump a version and its digests together.
TOOLS: dict[str, dict] = {
    "cargo-semver-checks": {
        "repo": "obi1kenobi/cargo-semver-checks",
        "tag": "v0.52.0",
        "assets": {
            "linux-x86_64": ("cargo-semver-checks-x86_64-unknown-linux-musl.tar.gz", "4fc67b86b97db25d0bb8b0b0b90210cdf59289c19af5b2ab75e1f6b6c2afc771"),
            "linux-aarch64": ("cargo-semver-checks-aarch64-unknown-linux-musl.tar.gz", "f340ac692d9f58cfafd4e272546fd08f48b87c2080ec575a695bfc7c494c4471"),
            "darwin-x86_64": ("cargo-semver-checks-x86_64-apple-darwin.tar.gz", "c0ca4c5696b8ce3ec6ba1342cede0d91af3ef8884e0e0eec01910052a9f239b1"),
            "darwin-aarch64": ("cargo-semver-checks-aarch64-apple-darwin.tar.gz", "5fcfc7bdf38a7c123c0b423d94300814aefd4169cac330423bebcb5383fe8548"),
            "windows-x86_64": ("cargo-semver-checks-x86_64-pc-windows-msvc.tar.gz", "933681f469618d4f134e5da8d134439343fe9363e80c29504bf490a727032dae"),
        },
    },
    "cargo-shear": {
        "repo": "Boshen/cargo-shear",
        "tag": "v1.14.1",
        "assets": {
            "linux-x86_64": ("cargo-shear-x86_64-unknown-linux-musl.tar.gz", "7b4cec5ec12e22717670721ace1edbd97a65cb9e08864466d292a3009bb85d1a"),
            "linux-aarch64": ("cargo-shear-aarch64-unknown-linux-musl.tar.gz", "7b8c61cca4f2628cbc847ba4dfda37924b8dd2dba8ba19fe4107797f87e6b3ea"),
            "darwin-x86_64": ("cargo-shear-x86_64-apple-darwin.tar.gz", "c414e63bdc08205c19b276456fc8ac5af6e33c3f2b40086a782fedb7c13e5567"),
            "darwin-aarch64": ("cargo-shear-aarch64-apple-darwin.tar.gz", "925a8e005a4966ce1e3f63d70743dbc68dd16e3369eea9aa91cfcb3ba61727cf"),
            "windows-x86_64": ("cargo-shear-x86_64-pc-windows-msvc.tar.gz", "2e87bf0f9fa80c66ded35864ae288d2568ecc8c976bbbca98cfaea34737a194d"),
        },
    },
}


class InstallError(Exception):
    pass


def host_key() -> str:
    system = {"linux": "linux", "darwin": "darwin", "windows": "windows"}.get(platform.system().lower())
    machine = {"x86_64": "x86_64", "amd64": "x86_64", "aarch64": "aarch64", "arm64": "aarch64"}.get(platform.machine().lower())
    if not system or not machine:
        raise InstallError(f"no pinned archive for {platform.system()} {platform.machine()}")
    return f"{system}-{machine}"


def binary_name(tool: str, key: str | None = None) -> str:
    """The file name of `tool` under target/tools/ on the host `key` (default: this host): `.exe` on Windows."""
    return tool + (".exe" if (key or host_key()).startswith("windows") else "")


def fetch(url: str) -> bytes:
    if not url.startswith("https://"):
        raise InstallError(f"refusing a non-https url: {url}")
    with urllib.request.urlopen(url, timeout=120) as response:  # noqa: S310 - https checked above
        return response.read()


def install(tool: str, dest: Path, tools: dict = TOOLS, fetcher=fetch, key: str | None = None) -> Path:
    """Fetch, verify and unpack one tool; return the installed binary path."""
    pin = tools[tool]
    key = key or host_key()
    if key not in pin["assets"]:
        raise InstallError(f"{tool} has no pinned archive for {key}")
    name, expected = pin["assets"][key]
    url = f"https://github.com/{pin['repo']}/releases/download/{pin['tag']}/{name}"
    data = fetcher(url)
    found = hashlib.sha256(data).hexdigest()
    if found != expected:
        raise InstallError(f"sha256 mismatch for {url}: expected {expected}, found {found}")
    binary = binary_name(tool, key)
    dest.mkdir(parents=True, exist_ok=True)
    with tarfile.open(fileobj=io.BytesIO(data), mode="r:gz") as archive:
        members = [m for m in archive.getmembers() if m.isfile() and Path(m.name).name == binary]
        if len(members) != 1:
            raise InstallError(f"{name} holds {len(members)} files named {binary}, expected 1")
        stream = archive.extractfile(members[0])
        assert stream is not None
        target = dest / binary
        target.write_bytes(stream.read())
    target.chmod(target.stat().st_mode | stat.S_IXUSR | stat.S_IXGRP | stat.S_IXOTH)
    return target


def installed(tool: str, dest: Path, tools: dict = TOOLS, key: str | None = None) -> bool:
    """True when `dest` already holds the pinned version of `tool`.

    The binary is asked for `--version`; a missing, unrunnable or differently versioned binary
    returns False, so `main` installs it again over the old file.
    """
    binary = dest / binary_name(tool, key)
    if not binary.is_file():
        return False
    try:
        done = subprocess.run([str(binary), "--version"], capture_output=True, text=True, timeout=30)
    except (OSError, subprocess.SubprocessError):
        return False
    want = tools[tool]["tag"].removeprefix("v")
    return done.returncode == 0 and re.search(rf"(?<![\w.]){re.escape(want)}(?![\w.])", done.stdout + done.stderr) is not None


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("tools", nargs="*", default=sorted(TOOLS), help="tool names; default: all")
    parser.add_argument("--dest", default="target/tools", type=Path)
    args = parser.parse_args(argv)
    try:
        for tool in args.tools:
            if tool not in TOOLS:
                raise InstallError(f"unknown tool {tool}; known: {', '.join(sorted(TOOLS))}")
            if installed(tool, args.dest):
                print(f"{tool} {TOOLS[tool]['tag']} already installed in {args.dest}")
            else:
                print(install(tool, args.dest))
    except InstallError as error:
        print(f"install_tool: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
