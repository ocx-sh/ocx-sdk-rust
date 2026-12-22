# Plan: the new `ocx-sdkgen` argument shapes

## Status

- State:   done
- Feature-branch: hex/sdkgen-argument-shapes
- Tier:    low
- Tier-grammar: 5
- Updated: 2026-12-22
- Next:    none
- Reviewed: 831d2d4a4e66f0adda4647f1386297688148df13

---

## Overview

**Issue/Ticket:** [ocx-sh/ocx#877](https://github.com/ocx-sh/ocx/issues/877)
**Related ADR:** [adr_ocx_sdk_rust_architecture.md](../adrs/adr_ocx_sdk_rust_architecture.md)
**Research:** skipped, two-way until the 0.2.0 release, and the generator change is already decided and merged upstream.

The tier is `low` by explicit request. The change touches more than one file, but one pipeline of mechanical steps
covers it: the generator makes the API decision, and this repository follows it.

## Objective

Regenerate the crate from the canary that carries the new argument shapes, move the hand-written call sites, and bump
the version to 0.2.0, because 0.1.1 is on crates.io and the setters change incompatibly.

## Key decisions

| Decision | Rationale |
|---|---|
| The pins move first, with no `SDKGEN_SOURCE` run | The canary is published, so the tree is generated once, from the recorded package. |
| `sdkgen` stays at `ghcr.io/ocx-sh/ocx/sdkgen`; only the tag and digest move | A change of repository is not part of the work order. |
| One new test in `tests/api.rs` for the three shapes | The generated layer is tested upstream; this pins what a caller of this crate can write. |
| The dependency line in `docs/reference/api.md` moves to `0.2` | It names the version to install and would be wrong after the bump. |

## Component contracts

- **C-001** Generator records: `ocx.toml` (`sdkgen`, `ocx`), `ocx.lock`, `Cargo.toml` `sdkgen` and both `PROVENANCE`
  files name one canary, and the vendored files equal the content of that canary. `scripts:records` and
  `sdkgen:corpus-check` pass.
- **C-002** `src/generated/` equals the output of the recorded generator. `sdkgen:check` passes.
- **C-003** A flag pair is one setter. `with_verify(false)` compiles, differs from an unset value and from
  `with_verify(true)`. `with_no_verify` and `with_no_probe` do not exist.
- **C-004** A choice setter takes its enum from the crate root and refuses a string with E0308 alone.
- **C-005** A flag with an optional value has a bare setter, and the last call wins.
- **C-006** Every `compile_fail` doctest reports only its pinned code. `rust:compile-fail` passes.
- **C-007** `rust:semver` against v0.1.1 reports only breaks the generator change intends, and the version is 0.2.0.

## User-experience scenarios

| ID | Action | Expected outcome | Error cases |
|---|---|---|---|
| S-001 | A caller logs in with `with_probe(false)` | `ocx login` gets `--no-probe` and stores the credentials | A string for a choice flag does not compile (E0308) |

## Interface changes

The setters of the generated argument structs change shape. The generator decides them; this crate re-exports them.

::::interface-change[Argument setters]{#ic-argument-setters surface=rust-api kind=changed compat=breaking}
| Flag shape | Before | After |
|---|---|---|
| `--x` / `--no-x` pair | two `bool` setters | one `bool` setter over an optional value |
| closed value set | `impl Into<String>` | a `#[non_exhaustive]` enum at the crate root |
| optional value | value only | a value setter and a `_bare` setter |

:::example[Setters before]{#ex-setters-before mode=pseudo side=before shape=code}
```rust
PackagePullArgs::new(["cmake:3.28"]).with_no_verify(true);
EnvArgs::new().with_lazy_mode("never");
```
:::

:::example[Setters after]{#ex-setters-after mode=pseudo side=after shape=code}
```rust
PackagePullArgs::new(["cmake:3.28"]).with_verify(false);
EnvArgs::new().with_lazy_mode(LazyModeChoice::Never);
EnvArgs::new().with_ci_bare();
```
:::
::::

:::evidence[A caller writes the three shapes]{#ev-setters level=contract source=cited result=unknown covers=ic-argument-setters}
Test: a_flag_pair_a_choice_and_a_bare_flag_are_typed_setters
The test is in `tests/api.rs`.
:::

:::not-verified{#nv-1}
- The argv each setter sends is tested in ocx-sh/ocx, not here, except `--no-probe` of the login test.
:::

## Parallelization

| Pipeline | Scope | Expected Files | Wave | Depends on | Marks | Status |
|----------|-------|----------------|------|------------|-------|--------|
| P1 | Covers C-001, C-002, C-003, C-004, C-005, C-006, C-007, S-001 | `ocx.toml`, `ocx.lock`, `Cargo.toml`, `Cargo.lock`, `tests/conformance/PROVENANCE`, `tests/fixtures/contract/PROVENANCE`, `tests/fixtures/contract/cli.json`, `src/generated/commands.rs`, `src/generated/contract.rs`, `src/generated/env.rs`, `src/generated/spawn.rs`, `src/surface.rs`, `tests/api.rs`, `tests/integration/child.rs`, `docs/reference/api.md`, `docs/guide/troubleshooting/binary-contract.md` | 1 | — | | merged |

**Critical path:** P1

## Implementation steps

- [x] **Step P1.1:** move both pins, lock, records and vendored content to the canary. Covers C-001.
- [x] **Step P1.2:** `task sdkgen:generate`. Covers C-002.
- [x] **Step P1.3:** move the call sites and the E0451 doctest, add the E0308 doctest and the `tests/api.rs` test.
  Covers C-003, C-004, C-005, C-006, S-001 (`a_stdin_secret_never_reaches_argv` runs the login).
- [x] **Step P1.4:** `task rust:semver`, then `task release:bump-files VERSION=0.2.0` and the dependency line in
  `docs/reference/api.md`. Covers C-007.
- [ ] Integration gate `task verify` beside `/hex-review`; the release gate runs in `/hex-finalize`.

## Risks

| Risk | Mitigation |
|---|---|
| The canary is pruned before the merge | Move both pins to the newest canary and regenerate. |
| A generator defect shows up here | Fix it in ocx-sh/ocx, then move the pins. Nothing is worked around in this repository. |

## Execution notes

- Canary: `0.7.0-canary_20261222000357`, built from ocx-sh/ocx `3f0fa3686b8a341321dfe00ba2c8d3bef4a8c921`.
- The steps ran inline on the feature branch, without a pipeline worktree, because the goal text forbids an extra one.
- Not in the work order: the generated `contract::MINIMUM_OCX` moved from 0.6.4 to 0.7.0, so two documentation pages
  that explained the gap between it and `minimum-ocx` changed.
- `rust:semver` against v0.1.1 names 43 removed `with_no_*` setters and nothing else, each with a positive twin. It
  does not see the 38 setters that now take an enum instead of a string. At version 0.2.0 it passes.
- First integration gate: red, only because host port 5000 was busy for a moment. The rerun uses `REGISTRY_PORT=5055`.
- Review round 1: `Error::Unsupported` depends on a missing contract, not on the release number. The troubleshooting
  page and the commit message said otherwise and were corrected.
- Second integration gate, on `c65563d`: every step passed except `docs:a11y`, which could not start Chromium because
  this machine lacks ten system libraries. With `LD_LIBRARY_PATH` set to an unpacked library set, as
  `site/a11y/README.md` describes, that step passed too.
- Review round 2: the enum scan in `tests/api.rs` now also reads `generated/commands.rs`, where the choice enums are.
