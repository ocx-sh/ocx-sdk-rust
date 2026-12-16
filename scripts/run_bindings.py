#!/usr/bin/env python3
"""Run the integration suite once per `ocx.sh/ocx/cli` binding of `[group.test.tools]`.

Usage: run_bindings.py [--registry-free] [--task <task executable>]

Each run resolves the binding's binary with `task test:binary` and sets, for nextest:
  OCX_SDK_TEST_BINARY  the binding's binary
  OCX_SDK_TEST_EXPECT  accept or refuse (see binding_plan.py)
  OCX_SDK_TEST_CORE    the tested core version of Cargo.toml
For an accepted binding the binary's directory also leads PATH and OCX_BINARY_PIN names the binary:
`ocx exec -- task ...` runs under an outer ocx that pins itself, and the SDK reads the pin before PATH.
A refused binding runs only the refusal tests. With --registry-free the tests that need the local
registry (`roundtrip`, `child`) are left out; the caller then needs no container.
Exit 0 when every run passed, 1 otherwise.
"""
from __future__ import annotations

import argparse
import os
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import binding_plan  # noqa: E402
import nextest_run  # noqa: E402

NEEDS_REGISTRY = "(test(/^roundtrip::/) | test(/^child::/))"


def filterset(expect: str, registry_free: bool) -> str:
    if registry_free:
        return f"binary(integration) & not {NEEDS_REGISTRY}"
    if expect == "accept":
        return "binary(integration) | binary(bootstrap) | binary(docs)"
    return "binary(integration)"


def environment(base: dict, binary: str, expect: str, core: str) -> dict:
    env = {**base, "OCX_SDK_TEST_BINARY": binary, "OCX_SDK_TEST_EXPECT": expect, "OCX_SDK_TEST_CORE": core}
    if expect == "accept":
        env["PATH"] = os.pathsep.join([str(Path(binary).parent), base.get("PATH", "")])
        env["OCX_BINARY_PIN"] = binary
    return env


def binary_of(task: str, binding: str) -> str:
    done = subprocess.run([task, "test:binary", f"BINDING={binding}"], capture_output=True, text=True)
    if done.returncode != 0 or not done.stdout.strip():
        sys.stderr.write(done.stderr)
        raise SystemExit(f"run_bindings: no binary for binding {binding!r}")
    return done.stdout.strip().splitlines()[-1]


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--registry-free", action="store_true")
    parser.add_argument("--task", default="task")
    args = parser.parse_args(argv)
    rows = binding_plan.plan()
    if not rows:
        print("run_bindings: no ocx.sh/ocx/cli binding in [group.test.tools] of ocx.toml", file=sys.stderr)
        return 1
    core = binding_plan.tested_core()
    status = 0
    for binding, expect in rows:
        binary = binary_of(args.task, binding)
        print(f"== run_bindings: binding={binding} expect={expect} binary={binary}", flush=True)
        env = environment(os.environ, binary, expect, core)
        code = nextest_run.run(f"integration-{binding}", "integration", ["-E", filterset(expect, args.registry_free)], env=env)
        status = status or (1 if code else 0)
    return status


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
