#!/usr/bin/env python3
"""Fail unless every record of the tested `ocx` version and the generator agrees.

Version records, all `X.Y.Z`:
  Cargo.toml        [package.metadata.ocx-sdk] tested-ocx
  src/bootstrap/mod.rs   the TESTED_OCX constant
  ocx.toml          the core version of the `ocx` binding in [group.test.tools]
  README.md         "tested against `ocx` X.Y.Z"
  docs/reference/api.md  "Tested `ocx`: X.Y.Z", and "Minimum `ocx`: X.Y.Z" against `minimum-ocx`
Generator records: the `generator:` line of both PROVENANCE files equals the `sdkgen` record of
Cargo.toml, in either form (git+<url>@<sha> or <ref>:<tag>@sha256:<digest>). The `commit:` line is
information only. Exits 1 with one line per disagreement or unreadable record.
"""
from __future__ import annotations

import re
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
PROVENANCE = ("tests/conformance/PROVENANCE", "tests/fixtures/contract/PROVENANCE")


def _first(pattern: str, text: str) -> str | None:
    match = re.search(pattern, text, re.M)
    return match.group(1) if match else None


def records(root: Path) -> tuple[dict[str, str | None], dict[str, str | None]]:
    """(tested-version records, generator records), each name to its value or None when absent."""
    manifest = tomllib.loads((root / "Cargo.toml").read_text())["package"]["metadata"]["ocx-sdk"]
    binding = tomllib.loads((root / "ocx.toml").read_text())["group"]["test"]["tools"].get("ocx", "")
    api = (root / "docs/reference/api.md").read_text()
    versions = {
        "Cargo.toml tested-ocx": manifest.get("tested-ocx"),
        "src/bootstrap/mod.rs TESTED_OCX": _first(r'TESTED_OCX: &str = "([^"]+)"', (root / "src/bootstrap/mod.rs").read_text()),
        "ocx.toml ocx binding": _first(r"^ocx\.sh/ocx/cli:(\d+\.\d+\.\d+)", binding),
        "README.md": _first(r"tested against `ocx` (\d+\.\d+\.\d+)", (root / "README.md").read_text()),
        "docs/reference/api.md Tested": _first(r"Tested `ocx`: (\d+\.\d+\.\d+)", api),
        "docs/reference/api.md Minimum": _first(r"Minimum `ocx`: (\d+\.\d+\.\d+)", api),
    }
    versions["minimum-ocx"] = manifest.get("minimum-ocx")
    generators = {"Cargo.toml sdkgen": manifest.get("sdkgen") or None}
    for name in PROVENANCE:
        generators[name] = _first(r"^generator: (\S+)\s*$", (root / name).read_text())
    return versions, generators


def findings(root: Path = ROOT) -> list[str]:
    versions, generators = records(root)
    out = [f"{name}: no version found" for name, value in versions.items() if value is None]
    tested = {k: v for k, v in versions.items() if v is not None and k != "minimum-ocx" and "Minimum" not in k}
    if len(set(tested.values())) > 1:
        out.append("tested ocx version differs: " + ", ".join(f"{k}={v}" for k, v in tested.items()))
    if versions["minimum-ocx"] != versions["docs/reference/api.md Minimum"] and versions["docs/reference/api.md Minimum"]:
        out.append(
            f"minimum ocx differs: Cargo.toml minimum-ocx={versions['minimum-ocx']}, "
            f"docs/reference/api.md={versions['docs/reference/api.md Minimum']}"
        )
    out += [f"{name}: no generator record found" for name, value in generators.items() if value is None]
    found = {k: v for k, v in generators.items() if v is not None}
    if len(set(found.values())) > 1:
        out.append("generator record differs: " + ", ".join(f"{k}={v}" for k, v in found.items()))
    return out


def main() -> int:
    problems = findings()
    for problem in problems:
        print(f"version_records: {problem}", file=sys.stderr)
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
