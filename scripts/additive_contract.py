#!/usr/bin/env python3
"""Prove an additive contract change regenerates to a non-breaking release.

Two contract dirs are written from the vendored base (tests/fixtures/contract):
  additive  `ocx clean` gains an optional `--quiet` switch and the `Clean` report gains an optional `note` string
  negative  `ocx clean` gains a required positional `target` (a break by any reading)
Each is regenerated into a temp copy of the crate with `ocx-sdkgen --contract`, then
`cargo semver-checks check-release --all-features --baseline-root <this crate>` runs on the copy.
The additive case must report no break, and `tests/api.rs` (the crate as a dependent writes it) must
still compile against the regenerated copy. The negative control must be red.
`SDKGEN_SOURCE=<ocx checkout>` overrides the generator, as for sdkgen_check.py.
"""
from __future__ import annotations

import copy
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import install_tool  # noqa: E402
import sdkgen_check  # noqa: E402

ROOT = sdkgen_check.ROOT
BASE = ROOT / "tests" / "fixtures" / "contract"
SEMVER = ROOT / "target" / "tools" / install_tool.binary_name("cargo-semver-checks")
CRATE_ENTRIES = ("Cargo.toml", "Cargo.lock", "README.md", "LICENSE", "src", "examples")
LINT = re.compile(r"^--- failure (\w+):", re.M)
ADDED_FIELD = re.compile(r"^\s+field (\w+\.\w+) in ", re.M)


def breaks(output: str) -> tuple[set[str], set[str]]:
    """The failed lints and the `Struct.field` names semver-checks reports as added."""
    return set(LINT.findall(output)), set(ADDED_FIELD.findall(output))


def _args(document: dict, command: str) -> list:
    return next(c for c in document["root"]["commands"] if c["path"] == [command])["args"]


def additive(base: Path, dest: Path) -> None:
    """Copy `base` to `dest` with one optional report field and one optional flag added."""
    shutil.copytree(base, dest)
    cli = json.loads((dest / "cli.json").read_text())
    flag = copy.deepcopy(next(a for a in _args(cli, "clean") if a["id"] == "force"))
    flag.update(id="quiet", long="quiet", help="Print nothing but the report")
    _args(cli, "clean").append(flag)
    (dest / "cli.json").write_text(json.dumps(cli, indent=2) + "\n")
    reports = json.loads((dest / "reports.json").read_text())
    reports["$defs"]["Clean"]["properties"]["note"] = {"type": "string", "description": "Free text the clean attached."}
    (dest / "reports.json").write_text(json.dumps(reports, indent=2) + "\n")


def negative(base: Path, dest: Path) -> None:
    """Copy `base` to `dest` with one required positional added to `ocx clean`."""
    shutil.copytree(base, dest)
    cli = json.loads((dest / "cli.json").read_text())
    positional = copy.deepcopy(next(a for a in _args(cli, "remove") if a["id"] == "identifiers"))
    positional.update(id="target", position=1, repeatable=False, value_name="TARGET", help="What to clean")
    positional["num_args"] = {"min": 1, "max": 1}
    _args(cli, "clean").append(positional)
    (dest / "cli.json").write_text(json.dumps(cli, indent=2) + "\n")


def copy_crate(dest: Path) -> None:
    dest.mkdir()
    for entry in CRATE_ENTRIES:
        source = ROOT / entry
        if source.is_dir():
            shutil.copytree(source, dest / entry)
        elif source.exists():
            shutil.copy2(source, dest / entry)


def regenerate(contract: Path, crate: Path) -> None:
    """Regenerate crate/src/generated from `contract` with the generator the record (or SDKGEN_SOURCE) names."""
    record, lock_text = sdkgen_check.read_inputs()

    def runner(cmd: list[str], cwd: Path | None = None) -> None:
        installing = cmd[:2] == ["cargo", "install"]
        sdkgen_check.run(cmd if installing else [*cmd, "--contract", str(contract)], cwd)

    out = crate / "generated.tmp"
    sdkgen_check.generate(record, out, os.environ, runner, lock_text)
    shutil.rmtree(crate / "src" / "generated")
    shutil.move(out, crate / "src" / "generated")


def semver_check(crate: Path) -> tuple[int, str]:
    """Exit code and combined output of semver-checks on `crate` against this crate."""
    cmd = [str(SEMVER), "semver-checks", "check-release", "--all-features", "--baseline-root", str(ROOT),
           "--manifest-path", str(crate / "Cargo.toml")]
    done = subprocess.run(cmd, capture_output=True, text=True, env={**os.environ, "CARGO_TARGET_DIR": str(crate / "target")})
    return done.returncode, done.stdout + done.stderr


def api_check(crate: Path) -> tuple[int, str]:
    """Exit code and output of `cargo check --test api` on `crate`: the dependent-side API test still compiles."""
    (crate / "tests").mkdir()
    shutil.copy2(ROOT / "tests" / "api.rs", crate / "tests" / "api.rs")
    # On Windows api.rs includes support/fake.rs.
    shutil.copytree(ROOT / "tests" / "support", crate / "tests" / "support")
    cmd = ["cargo", "check", "--test", "api", "--all-features", "--locked", "--manifest-path", str(crate / "Cargo.toml")]
    done = subprocess.run(cmd, capture_output=True, text=True, env={**os.environ, "CARGO_TARGET_DIR": str(crate / "target")})
    return done.returncode, done.stdout + done.stderr


def run_case(build, base: Path = BASE, check_api: bool = False) -> tuple[int, str]:
    """Regenerate the crate copy from the built contract; semver-check it, and with `check_api` compile tests/api.rs."""
    with tempfile.TemporaryDirectory() as tmp:
        contract, crate = Path(tmp) / "contract", Path(tmp) / "crate"
        build(base, contract)
        copy_crate(crate)
        regenerate(contract, crate)
        code, output = semver_check(crate)
        if check_api and code == 0:
            code, output = api_check(crate)
        return code, output


def main() -> int:
    if not SEMVER.exists():
        print(f"additive-proof: {SEMVER} is missing; run `task tools:install`", file=sys.stderr)
        return 1
    status = 0
    code, output = run_case(additive, check_api=True)
    if code == 0:
        print("additive-proof: additive case is non-breaking and tests/api.rs compiles")
    else:
        print(f"additive-proof: additive case is not a non-breaking change:\n{output}", file=sys.stderr)
        status = 1
    code, output = run_case(negative)
    if code == 0:
        print("additive-proof: negative control reported no break", file=sys.stderr)
        status = 1
    elif not breaks(output)[0]:
        print(f"additive-proof: negative control failed without naming a semver break:\n{output}", file=sys.stderr)
        status = 1
    else:
        print("additive-proof: negative control red, as required")
    return status


if __name__ == "__main__":
    sys.exit(main())
