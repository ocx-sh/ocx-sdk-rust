# ocx-sdk-rust

The Rust SDK for `ocx`. The crate `ocx-sdk` wraps the `ocx` command line as typed calls. Rust programs that drive `ocx` use it.

## Purpose

Publish `ocx-sdk` to crates.io as a library. Most of the API is generated from the `ocx` contract. A hand-written layer adds retry, cancellation and the optional `bootstrap` feature, which fetches the `ocx` binary.

## Setup

```sh
ocx exec -- task setup
```

Pulls every tool from `ocx.toml`, installs the grim client directories and arms the git hooks. Re-running it is a no-op.

## Verify

```sh
ocx exec -- task verify
```

The gate `verify-basic` runs, in its order: `ci:lint`, `lock:check`, `baseline:check`, `secrets`, `workflows:lint`, `ci:test`, `ci:docs`. `ci:test` needs docker for the integration registry. JUnit reports land in `target/reports/junit/`. Every task has a body; none is a stub.

Tasks in `taskfile.yml` and `taskfiles/`:

- `ci:lint`: `scripts:test`, `scripts:records` (tested-ocx and generator records agree), `rust:fmt`, `rust:clippy` (with the per-code ratchet), `rust:doc`, `rust:deny` (all features), `rust:semver`, `rust:package`, `rust:publish-dry-run`, `rust:shear`, `family:check`, `sdkgen:check`, `sdkgen:corpus-check`.
- `ci:test`: `rust:build`, `rust:test` (unit tier, then doctests), `rust:compile-fail` (each `compile_fail,E####` doctest reports only its pinned code), `test:conformance`, `test:bootstrap`, `test:docs`, `rust:msrv`, `rust:msrv-unlocked`, `test:integration` (once per `ocx.sh/ocx/cli` binding of `ocx.toml`; `test:binary BINDING=ocx` prints a binding's binary).
- `ci:docs`: `docs:check`, `docs:build`, `docs:a11y`.
- `ci:deep` (nightly `verify-deep`, three OS): `test:deep` (unit, conformance, bootstrap, registry-free integration), `sdkgen:additive-proof`, `cargo deny check advisories`.
- `test:windows`: the unit tier on the Windows host from WSL, staged under `OCX_WINTEST_DIR` (for example `/mnt/c/Users/<you>/ocx-sdk-wintest`) through `scripts/wintest.sh`; it prints one skip line when the variable is unset.
- `release:verify`, `release:dry-run`, `release:validate VERSION=x.y.z`, `release:bump-files`; `release.yml` takes a `version` and a `dry_run` input.
- `tools:install` puts the pinned `cargo-semver-checks` and `cargo-shear` into `target/tools/`; the tasks that need them depend on it, and it leaves a tool alone when `--version` shows the pin.
- `rust:semver` compares with the newest `vX.Y.Z` tag merged into `HEAD` that does not point at `HEAD`, else with the first commit on `origin/main` whose tree has `Cargo.toml`, and prints a loud skip line when neither exists or that commit is `HEAD` (`scripts/semver_baseline.py`).
- `baseline:check` and `lock:check` come from the template.

Quick unit run without the gate: `ocx exec -- task test:unit`.

## Layout

- `src/` holds the hand-written crate: `lib.rs`, `session.rs`, `retry.rs` and `bootstrap/`.
- `src/generated/` holds code emitted by `sdkgen`. Never edit it by hand. Change the `ocx` contract or the generator, then run `task sdkgen:check`.
- `examples/` holds the programs the docs show, one file per `// doc: <slug>` key. `tests/docs.rs` runs each one and compares it with its page.
- `tests/` holds the integration tests: `integration.rs`, `bootstrap*.rs`, `docs.rs`, with `fixtures/`, `support/` and `conformance/`. Unit tests sit beside the code, and `src/conformance_tests.rs` holds the conformance cases.
- `docs/` is the documentation site source (`concepts/`, `guide/`, `reference/`).
- `agentic/rules/` holds repo-local agent rules, the path sources in `grimoire.toml`. `rust-library.md` lists where this library deviates from the house Rust rules.
- `scripts/` holds helper scripts such as `install_tool.py`, with tests in `scripts/tests/`.
- `taskfiles/` holds the task definitions included by `taskfile.yml`.

## Baseline

This repo follows the [ocx-sh/conventions](https://github.com/ocx-sh/conventions) baseline, rendered by copier (`.copier-answers.yml`).
Template-owned files (`taskfiles/baseline.taskfile.yml`, `.pre-commit-config.yaml`, `cliff.toml`, `renovate.json`, `CLAUDE.md`, `.github/workflows/verify-*.yml`, ...) must never be hand-edited: change ocx-sh/conventions, then run `ocx exec -- task copier:update`. `task baseline:check` fails on drift.
