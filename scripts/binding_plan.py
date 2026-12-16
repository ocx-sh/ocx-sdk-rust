#!/usr/bin/env python3
"""The `ocx.sh/ocx/cli` bindings of `[group.test.tools]` and what each is expected to do.

Prints `<binding> accept|refuse` per line: `accept` when the binding's core version (`X.Y.Z` of
its tag) equals `tested-ocx` of Cargo.toml, `refuse` otherwise. `--tested` prints `tested-ocx`.
"""
from __future__ import annotations

import re
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
CLI = "ocx.sh/ocx/cli"


def tested_core(root: Path = ROOT) -> str:
    with open(root / "Cargo.toml", "rb") as handle:
        return tomllib.load(handle)["package"]["metadata"]["ocx-sdk"]["tested-ocx"]


def core_version(ref: str) -> str:
    """`X.Y.Z` of an `ocx.sh/ocx/cli:<tag>` reference."""
    match = re.match(r"\d+\.\d+\.\d+", ref.partition(":")[2])
    if not match:
        raise ValueError(f"no X.Y.Z core version in {ref!r}")
    return match.group(0)


def plan(root: Path = ROOT) -> list[tuple[str, str]]:
    with open(root / "ocx.toml", "rb") as handle:
        tools = tomllib.load(handle)["group"]["test"]["tools"]
    tested = tested_core(root)
    return [
        (name, "accept" if core_version(ref) == tested else "refuse")
        for name, ref in tools.items()
        if ref.partition(":")[0] == CLI
    ]


def main(argv: list[str]) -> int:
    if argv == ["--tested"]:
        print(tested_core())
        return 0
    rows = plan()
    if not rows:
        print(f"binding_plan: no {CLI} binding in [group.test.tools] of ocx.toml", file=sys.stderr)
        return 1
    for name, expect in rows:
        print(name, expect)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
