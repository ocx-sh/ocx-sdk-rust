# Plan: the `ocx-sdk` Rust crate and the SDK family rule

## Status

- State:   done
- Feature-branch: hex/sdk-family-contract
- Tier:    xhigh
- Tier-grammar: 5
- Updated: 2026-12-15
- Next:     none
- Reviewed: 89cafa0b078aaaffeb67d9f95e27e24582e5f1a1

---

## Overview

**Status:** Draft
**Author:** hex-plan planning worker
**Date:** 2026-12-15
**Issue/Ticket:** N/A (goal `.agents/goals/sdk-family-contract.md`)
**Related ADR:** [adr_ocx_sdk_rust_architecture.md](../adrs/adr_ocx_sdk_rust_architecture.md) (D1 to D10, C-001 to C-025, C-038 to C-041, S-001 to S-008, S-014)
**Related discussion:** [sdk-family-contract.md](../discussions/sdk-family-contract.md)
**Research:** skipped — covered by `.agents/research/*.md`

Scope: this repository only (`ocx-sdk-rust`, branch `hex/sdk-family-contract`). Work in
`../ocx`, `ocx-sh/index`, `../grimoire-lore`, `../conventions`, `../website`, the owner's
acts and the owner-machine runs is listed under [External acts](#external-acts) and run by
the meta-orchestrator. Every pipeline completes inside this repository without a merge
elsewhere.

Reversibility: two-way inside this branch; nothing is published. The one-way door (crate
name, constructor-and-setter generated API) closes at the first crates.io publish, which is
the owner's act and outside this plan. E1's merge into `ocx` main and E2's index claim are
granted and reversible only by a revert pull request.

## Objective

Build the `ocx-sdk` crate as the ADR decides: the committed `ocx-sdkgen` output under
`src/generated/`, a thin hand layer (`session`, `retry`, feature `bootstrap`), every family
clause behind a runnable check, a Starlight docs site for `/integrations/rust/`, and the
`sdk-family` rule bundle authored here. The regenerate-and-diff gate supports the pinned
`ghcr.io/ocx-sh/ocx/sdkgen` package; the switch to it is external act X1.

## Scope

### In Scope

- Conventions render (copier `v0.3.7`) plus every Rust-specific file the template lacks.
- The crate per ADR D1 to D9, its test tiers, the deep tier on three OS.
- CI gates in task form; a crates.io release workflow prepared, never run.
- Docs: `site/` Starlight shell, nine pages in `docs/` plus the troubleshooting entries, examples as compiled tests.
- The `sdk-family` rule, its reference skill and bundle under `lore/`, installed by path
  source; the repo-local deviation rule under `agent-config/`.
- Ready-to-paste would-be issues for the ungranted repositories, in a draft file.

### Out of Scope

- Merging this repository's PR, releasing, publishing to crates.io, repository secrets.
- Dispatching `ocx` `release.yml`; the `ocx` 0.7.0 release.
- The switch to the published sdkgen package (X1) and the Windows local run (X2); the
  meta-orchestrator runs both.
- An async API, Bazel, the Python rework, Java, `ocx-mirror` migration (X5).
- ADR R4 follow-ups: `ic-corpus-cases`, the `cli.json` mutating marker,
  `ic-sdkgen-kept-required`.

## Technical Approach

### Architecture Changes

The ADR's container diagram holds. Source order of the generated module over time:

```mermaid
flowchart LR
  accTitle: Where src/generated comes from
  accDescr: The contract wave generates from ocx main, GEN regenerates from the E1 branch, FIN records the pushed E1 commit, and external act X1 pins the published package and proves the output is byte identical.
  R0["ocx main at S0 (contract wave)"] --> GEN["E1 branch (GEN.1, FIN.2)"]
  GEN --> PKG["ghcr.io/ocx-sh/ocx/sdkgen canary (X1)"]
```

### Key Decisions

Decisions taken here to make the ADR executable. The fix round aligned the ADR with this
table, so no row departs from it.

| Decision | Rationale | Departs from ADR |
|----------|-----------|------------------|
| The contract wave generates `src/generated/` from `../ocx` `origin/main` (S0); GEN regenerates from the E1 branch. | In-repo work does not wait for E1. | none (ADR R0, R1) |
| Hand code built before GEN constructs no `*Args` and matches struct variants with `..`. | NET and BOOT land before GEN regenerates; GEN may not edit their files. | none (ADR R0) |
| IDIOM runs after GEN, and its contract tests are its first step, not the contract wave. | Session uses `ic-sdkgen-env-names` and retry uses `Exited.command` and the generated lists; S0 has none of them. | none; departs from the hex contract-wave rule |
| `src/retry.rs` is stubbed in the contract wave; `src/session.rs` is a module doc only until IDIOM.1. | Retry's signatures compile on S0; `Session::var` needs the generated `EnvName`. | none |
| Tests that build a generated `Error` variant live in the crate (`src/retry/tests.rs`, `src/session/tests.rs`). | After E1 the struct-like variants are `#[non_exhaustive]`; an external crate cannot build them. | none (ADR Consequences) |
| `sdkgen:check` reads three sources: `SDKGEN_SOURCE=<checkout>`, `git+https://github.com/ocx-sh/ocx@<sha>`, `ghcr.io/ocx-sh/ocx/sdkgen:<tag>@sha256:<hex>`. | The record moves S0 to the pushed E1 SHA (FIN.2) to the package (X1). | none (ADR D1 gate) |
| `ocx.toml` pins tags only; digests live in `ocx.lock`. | `../conventions` `v0.3.7` `scripts/baseline_check.py:28` (`REF`) accepts `X.Y.Z-canary_<ts>` and rejects `@sha256:`. | none (ADR D1 record) |
| The base contract documents for the additive proof are vendored in `tests/fixtures/contract/` with a provenance file. | The package ships none. | none (ADR S-007) |
| A wrapper `scripts/doc_examples_rs.py` adds the `.rs` row to `RUNNERS`. | `grim install` overwrites an edit to the installed lore script. | none (ADR D9 f) |
| `site/` carries a `pnpm patch` of `@ocx-sh/theme` adding the `/integrations/rust/` claim, marked `shortcut:`. | The theme throws at build when `base` is not a claim (`../website/packages/theme/src/starlight/index.mjs:219-221`); the claim (E5) has no grant. | none (ADR silent) |
| `cargo-nextest` and `cargo-deny` come from `ocx.toml`; `cargo-semver-checks` and `cargo-shear` come from pinned archives checked by sha256, installed by CW.4. | The index has packages for the first two only (`ocx --remote index list`, 2026-12-15); a shared tool belongs to the contract wave. | none |
| `rust:semver` skips with a printed reason when the baseline has no crate. | `main` has no `Cargo.toml` before this PR merges. | none (ADR D8) |
| No root re-export of hand types; callers write `ocx_sdk::session::Session`. | An explicit root item shadows a generated item without warning (C-038). | none (ADR D1) |
| Bootstrap splits into NET (`http`, `manifest`, `archive`) and BOOT (options, discover, cache, ensure) along a crate-private seam fixed in CW.3. | BOOT was the longest chain; the seam is three functions and two data types. | none |
| The bootstrap end-to-end suite (`tests/bootstrap.rs`) is INTEG's. | It needs NET, BOOT and the E1 contract the real binary must match (C-039). | none (ADR D9 e) |
| SITE runs the ux-quality accessibility gate instead of a Lighthouse budget. | UX-VERIFY-07 requires the axe gate for rendered pages; UX-VERIFY-24 bars a Lighthouse score as evidence. | none (ADR silent) |
| No `C-`/`S-` id or plan path in any code comment; test names state the behaviour. | LNK-01; traceability lives in this plan. | none |

## Component Contracts

ADR contracts C-001 to C-025 and C-038 to C-041 apply unchanged; this list names them and
adds the ones the ADR leaves to the plan.

- **C-001** Root surface — ADR § Contracts 1.
- **C-002** Default dependencies — ADR § Contracts 1.
- **C-003** Generated code unchanged — ADR § Contracts 1.
- **C-004** Argument construction: required arguments in `new`, private fields — ADR § Contracts 1.
- **C-005** Non-exhaustive outputs, `Exited.command` — ADR § Contracts 1.
- **C-038** Root names disjoint from `session`, `retry`, `bootstrap` — ADR § Contracts 1.
- **C-006** to **C-009** Session `var` and `secret`, apply order, redaction, per-child variation — ADR § Contracts 2.
- **C-010** to **C-014** Retry policy, classification, run on the error's command, delay, generated command sets — ADR § Contracts 3.
- **C-015** to **C-024** Bootstrap options, discover, ensure, acceptance, manifest and download, extraction, cache, `Found`, errors, no machine change — ADR § Contracts 4.
- **C-039** Contract-map match on adoption — ADR § Contracts 4.
- **C-040** Proxy variables from the snapshot — ADR § Contracts 4.
- **C-041** Install rules (`ETXTBSY`, lost race, access denied, rename aside, `force`, concurrency) — ADR § Contracts 4.
- **C-025** Per-call timeout and process-tree kill, first batch — ADR § Contracts 5.
- **C-026** Conventions render: template-owned files equal a render of `v0.3.7` with the
  answer set of `discover_conventions_render.md` §1; `task baseline:check` exits 0;
  `.copier-answers.yml` records `_commit: v0.3.7`. Error: drift names the file.
- **C-027** Lint gate: `task ci:lint` runs `cargo fmt --all -- --check`, `cargo clippy
  --all-targets --all-features --locked -- -D warnings`, the per-code ratchet against
  `clippy-warn-baseline.json` with `generated:<code>` and `<code>` keys, `cargo deny check
  bans licenses sources`, `rust:semver` (`--all-features`; baseline per ADR D8), `cargo
  package --locked`, `cargo publish --dry-run --locked`, `cargo shear`, `family:check`,
  `sdkgen:check`. Each red on a planted violation in its self-test.
- **C-028** MSRV, locked: `rust-version` is the higher of 1.88 and the `--all-features`
  dependency MSRV; `task rust:msrv` builds `--all-features --locked` on that toolchain inside
  `ci:test`.
- **C-042** MSRV, unlocked: `task rust:msrv-unlocked` copies the tree without `Cargo.lock`
  and runs `cargo check --all-features` on the MSRV toolchain with
  `CARGO_RESOLVER_INCOMPATIBLE_RUST_VERSIONS=fallback`, inside `ci:test`. Error: the
  failing dependency and its `rust-version` are printed.
- **C-029** Release workflow: `.github/workflows/release.yml` is `workflow_dispatch` only,
  `permissions: {}` at root, one publish job in environment `crates-io` holding the only
  `id-token: write`, `rust-lang/crates-io-auth-action` SHA-pinned, concurrency without
  cancel, `timeout-minutes`; `task workflows:lint` (actionlint, zizmor) is clean. Nothing in
  this plan runs it.
- **C-030** Docs gate: every page under `docs/` declares `doc_type` (and `doc_tier` where
  required) in a comment in its first 12 lines; `task docs:check` runs the docs-quality
  scripts in rule order, markdownlint and `ocx-site check`; `task docs:build` writes
  `site/dist` with base `/integrations/rust/`; `task docs:a11y` runs the ux-quality gate
  steps 1 to 4 on the served build. Error: the failing page and row are named.
- **C-031** Doc examples: every `rust-run` fence starts with `// doc: <slug>`; its body
  equals the marked region of `tests/docs/<slug>.rs`, which declares the same key in its
  first 10 lines; the key diff both ways is empty, and a fence without a key or a module
  without a fence fails; examples that need a binary sit in a `live` module and run under
  the `integration` nextest profile.
- **C-032** Family checks: `task family:check` fails on `Command::new` outside
  `src/generated/`, a `.message` read outside it, a default-build direct dependency other
  than `serde` and `serde_json`, and `self setup` or a PATH or profile write in
  `src/bootstrap/`. Each case has a fixture that turns it red.
- **C-033** Integration suite: `task test:binary BINDING=<name>` prints the absolute path
  of a binding's binary. `task test:integration` reads every `ocx.sh/ocx/cli` binding of
  `[group.test.tools]` and runs nextest profile `integration` once per binding with
  `OCX_SDK_TEST_BINARY` and `OCX_SDK_TEST_EXPECT` (`accept` when the binding's core version
  equals `tested-ocx`, else `refuse`). A missing variable panics naming `task
  test:integration`. The default profile excludes `binary(integration)`,
  `binary(bootstrap)` and `test(/::live::/)`. The registry is `registry:2`, pinned by
  digest, on `localhost:5000` through `OCX_INSECURE_REGISTRIES`. `scripts/wintest.sh` runs
  the registry-free part on a Windows host named by `OCX_WINTEST_DIR`, and skips with a
  printed reason when `cmd.exe` is absent.
- **C-034** Family rule bundle: `lore/` mirrors the `../grimoire-lore` layout; the rule
  holds 11 rows `SDK-<AREA>-01`, each naming its check or `none yet` with `unverified:
  reading heuristic`; `check-artifacts.py` exits 0 on it; `grimoire.toml` installs it by
  path source.
- **C-035** Repo-local deviation rule: `agent-config/rust-library.md` lists every row of
  the ADR's `## Architectural deviations` with its reason, installed by path source.
- **C-036** Generator source modes: `[package.metadata.ocx-sdk] sdkgen` accepts the git and
  OCI forms of the Key Decisions; git mode parses `<repo>@<40-hex sha>` and refuses
  anything shorter; OCI mode asserts the digest equals the `ocx.lock` entry. The switch to
  the package and its byte-identical proof are X1.
- **C-037** Conformance harness: in-crate `src/conformance_tests.rs`; corpus root
  `$SDKGEN_CORPUS`, else `tests/conformance/`; floors 35 decode and 8 spawn cases; the
  vendored copy matches its `PROVENANCE` (sha256 per file) and the pinned commit.

## User-Experience Scenarios

ADR scenarios S-001 to S-008 and S-014 apply unchanged (ADR § Scenarios). Added:

| ID | Action | Expected outcome | Error cases |
|---|---|---|---|
| S-009 | A contributor runs `task verify` on a fresh clone with `ocx` installed | lint, test and docs pass | `cargo nextest run --profile integration` without the task panics naming `task test:integration` |
| S-010 | A pull request runs `verify-basic` | `basic-gate` is green | a one-byte edit in `src/generated/` reds the lint job at `sdkgen:check`, naming the file |
| S-011 | A reader opens the built site | nine pages in five sidebar groups under `/integrations/rust/`, plus one troubleshooting entry per error group (nine today, added in review so each printed message has a page) | a page without a declaration reds `docs:check`, naming the page |
| S-012 | An agent in an SDK repository with `sdk-family` installed edits the generated layer | the rule names clause 2 and its check; `task sdkgen:check` is red | none beyond the gate |
| S-013 | The owner dispatches `release.yml` after the `ocx` 0.7.0 release and the one-time token publish | the crate publishes through trusted publishing | a dispatch outside `main` or without environment approval publishes nothing |

## Interface changes

The upstream changes this design needs are the ADR's blocks `ic-sdkgen-additive`,
`ic-sdkgen-surface`, `ic-sdkgen-command-traits` (both halves and `Exited.command`),
`ic-sdkgen-env-names`, `ic-sdkgen-timeout`, `ic-sdkgen-msrv`, `ic-sdkgen-lint`,
`ic-sdkgen-package` and `ic-adr-n2-bootstrap`. External act E1 implements them; their
evidence is E1's PR in `ocx-sh/ocx`. This plan restates none. The surfaces of this
repository:

::::interface-change[ocx-sdk crate, new public API]{#ic-crate-api surface=ocx-sdk kind=added compat=compatible}
| Module | Items | Feature |
|---|---|---|
| root | the generated surface by glob re-export | default |
| `session` | `Session` with `var`, `secret`, `apply` over generated `env` names | default |
| `retry` | `RetryPolicy` (setters, `should_retry`, `delay`), `run`, `is_retryable` | default |
| `bootstrap` | `Options`, `discover`, `ensure`, `Found`, `Source`, `Channel`, `Error`, `TESTED_OCX` | `bootstrap` |

:::example[First use]{#ex-crate-first-use mode=pseudo shape=code side=only}
```rust
let ocx = Session::new().var(env::OCX_OFFLINE, "1").apply(Ocx::discover()?);
let args = PackagePullArgs::new(["ocx.sh/acme/tool:1.2.3"]);
let paths = retry::run(&RetryPolicy::default(), || ocx.package_pull(&args))?;
```
:::
::::

:::evidence[Session writes only manifest names]{#ev-crate-session level=unit source=planned result=not-run covers=ic-crate-api step=IDIOM.2}
Test: session_names_are_public_env_vars
:::

:::evidence[Mutating retry needs opt-in]{#ev-crate-retry level=unit source=planned result=not-run covers=ic-crate-api step=IDIOM.3}
Test: retry_mutating_needs_opt_in
:::

:::evidence[Ensure downloads and caches]{#ev-crate-bootstrap level=black-box source=planned result=not-run covers=ic-crate-api step=INTEG.5}
Test: ensure_downloads_and_caches
:::

:::evidence[External crate builds arguments through new and setters]{#ev-crate-api level=contract source=planned result=not-run covers=ic-crate-api step=GEN.2}
Test: external_crate_builds_args_through_setters
:::

::::interface-change[Crate manifest, generator record]{#ic-crate-metadata surface=crate-manifest kind=added compat=compatible}
`[package.metadata.ocx-sdk]` travels inside the published `.crate`.

:::example[Record after the package switch (X1)]{#ex-crate-metadata mode=pseudo shape=config side=only}
```toml
[package.metadata.ocx-sdk]
sdkgen = "ghcr.io/ocx-sh/ocx/sdkgen:0.7.0-canary_<ts>@sha256:<hex>"
minimum-ocx = "0.7.0"
tested-ocx = "0.7.0"
```
:::
::::

:::evidence[Digest must equal the lock entry]{#ev-crate-metadata level=unit source=planned result=not-run covers=ic-crate-metadata step=GATE.1}
Test: sdkgen_check_refuses_digest_unequal_to_lock
:::

::::interface-change[sdk-family rule]{#ic-family-rule surface=lore-rule kind=added compat=compatible}
An always-on rule (no `paths:`) every SDK repository installs; one row per family clause.

:::example[Two rule rows]{#ex-family-rule mode=pseudo shape=config side=only}
```pseudo
| 2  | Never hand-edit the generated layer; Python exempt until a backend exists | SDK-GEN-01   |
| 9  | Retry only what the wire marks retryable; no mutating command by default  | SDK-RETRY-01 |
```
:::
::::

:::evidence[Rule passes the lore artifact check]{#ev-family-rule level=static source=planned result=not-run covers=ic-family-rule step=LORE.1}
Test: check-artifacts.py over lore/rules/sdk-family.md
:::

::::interface-change[Docs site under /integrations/rust/]{#ic-docs-site surface=docs-site kind=added compat=compatible}
Nine pages; the API reference stays on docs.rs.

:::example[Built routes]{#ex-docs-site mode=pseudo shape=http side=only}
```pseudo
/integrations/rust/                     landing
/integrations/rust/guide/quickstart/    tutorial
/integrations/rust/reference/api/       reference, links to docs.rs
```
:::
::::

:::evidence[Site builds under its base]{#ev-docs-site level=static source=planned result=not-run covers=ic-docs-site step=SITE.1}
Test: task docs:build
:::

:::not-verified{#nv-1}
- No surface above has run; every example is a sketch.
- The upstream blocks are verified in E1, not here.
- Deploying to `/integrations/rust/` needs E5 and the owner's Bunny zone (E7).
- crates.io trusted publishing is registered by the owner after a token publish and never exercised here.
:::

## Parallelization

| Pipeline | Scope | Expected Files | Wave | Depends on | Marks | Status |
|----------|-------|----------------|------|------------|-------|--------|
| GATE | C-003, C-036, C-037, S-007, S-010 | `taskfiles/sdkgen.taskfile.yml`, `scripts/sdkgen_check.py`, `scripts/corpus_check.py`, `scripts/additive_contract.py`, `scripts/tests/test_sdkgen_check.py`, `scripts/tests/test_additive_contract.py`, `scripts/tests/fixtures/sdkgen/**`, `tests/fixtures/contract/**` | 1 | — | | merged |
| NET | C-019, C-020, C-023, C-040 | `src/bootstrap/http.rs`, `src/bootstrap/manifest.rs`, `src/bootstrap/archive.rs`, `src/bootstrap/tests_net.rs`, `tests/bootstrap_net.rs`, `tests/support/mod.rs`, `tests/support/archive.rs`, `tests/support/server.rs`, `tests/fixtures/dist/**` | 1 | — | review | merged |
| BOOT | C-015, C-016, C-017, C-018, C-021, C-022, C-023, C-024, C-039, C-040, C-041, S-003 | `src/bootstrap/mod.rs`, `src/bootstrap/options.rs`, `src/bootstrap/version.rs`, `src/bootstrap/target.rs`, `src/bootstrap/discover.rs`, `src/bootstrap/found.rs`, `src/bootstrap/cache.rs`, `src/bootstrap/ensure.rs`, `src/bootstrap/error.rs`, `src/bootstrap/tests_local.rs`, `tests/bootstrap_parity.rs`, `tests/fixtures/www-setup-knobs.toml` | 1 | — | hard | merged |
| CI | C-002, C-027, C-028, C-029, C-032, C-033, C-042, S-009, S-010, S-013 | `taskfile.yml`, `taskfiles/rust.taskfile.yml`, `taskfiles/family.taskfile.yml`, `taskfiles/release.taskfile.yml`, `rustfmt.toml`, `clippy.toml`, `deny.toml`, `scripts/clippy_ratchet.py`, `scripts/family_check.py`, `scripts/msrv_unlocked.sh`, `scripts/wintest.sh`, `scripts/tests/test_clippy_ratchet.py`, `scripts/tests/test_family_check.py`, `scripts/tests/test_release_workflow.py`, `scripts/compile_fail_check.py`, `scripts/semver_baseline.py`, `scripts/install_tool.py`, `scripts/nextest_run.py`, `scripts/run_bindings.py`, `scripts/binding_plan.py`, `scripts/version_records.py`, `scripts/tests/test_compile_fail_check.py`, `scripts/tests/test_semver_baseline.py`, `scripts/tests/test_install_tool.py`, `scripts/tests/test_nextest_run.py`, `scripts/tests/test_version_records.py`, `scripts/tests/test_wintest.py`, `taskfiles/tools.taskfile.yml`, `taskfiles/scripts.taskfile.yml`, `scripts/tests/fixtures/ci/**`, `.github/workflows/release.yml` | 1 | — | review | merged |
| SITE | C-030, C-031, S-011 | `site/package.json`, `site/pnpm-lock.yaml`, `site/astro.config.mjs`, `site/pnpm-workspace.yaml`, `site/tsconfig.json`, `site/src/**`, `site/scripts/**`, `site/patches/**`, `site/a11y/**`, `taskfiles/docs.taskfile.yml`, `scripts/doc_examples_rs.py`, `scripts/tests/test_doc_examples_rs.py` | 1 | — | | merged |
| LORE | C-034, C-035, S-012 | `lore/**`, `agent-config/rust-library.md`, `AGENTS.md` | 1 | — | | merged |
| GEN | C-001, C-004, C-005, C-025, C-038, S-007 | `src/generated/**`, `src/lib.rs`, `src/surface.rs`, `tests/api.rs`, `src/conformance_tests.rs` | 2 | GATE, NET, BOOT | | merged |
| IDIOM | C-006, C-007, C-008, C-010, C-011, C-012, C-013, C-014, S-004, S-005 | `src/session.rs`, `src/session/tests.rs`, `src/retry.rs`, `src/retry/tests.rs` | 3 | GEN | | merged |
| INTEG | C-007, C-009, C-017, C-019, C-021, C-033, C-039, C-041, S-001, S-002, S-003, S-006, S-008, S-009, S-014 | `taskfiles/test.taskfile.yml`, `.config/nextest.toml`, `tests/integration.rs`, `tests/integration/**`, `tests/bootstrap.rs`, `tests/bootstrap_windows.rs`, `tests/support/fake.rs`, `tests/support/fake_ocx.rs` | 4 | GEN, IDIOM | | merged |
| DOCS | C-030, C-031, S-011 | `docs/**`, `README.md`, `CHANGELOG.md`, `tests/docs.rs`, `tests/docs/**`, `tests/error_pages.rs`, `.agents/drafts/**` | 4 | GEN, IDIOM, SITE | | merged |
| FIN | C-026, C-027, C-034, C-035, C-036, S-010 | `Cargo.toml`, `Cargo.lock`, `ocx.toml`, `ocx.lock`, `test/ocx.toml`, `grimoire.toml`, `grimoire.lock`, `agent-config/sdk-family.md`, `clippy-warn-baseline.json`, `.claude/rules/sdk-family.md`, `.claude/rules/rust-library.md`, `.claude/skills/sdk-family-reference/**`, `.claude/skills/ocx-theme-components/**`, `.claude/skills/ocx-theme-deploy/**`, `.claude/skills/ocx-theme-icons/**`, `.claude/skills/ocx-theme-quality/**`, `.claude/skills/ocx-theme-setup/**`, `.claude/skills/ocx-theme-theming/**`, `.agents/skills/sdk-family-reference/**`, `.agents/skills/ocx-theme-components/**`, `.agents/skills/ocx-theme-deploy/**`, `.agents/skills/ocx-theme-icons/**`, `.agents/skills/ocx-theme-quality/**`, `.agents/skills/ocx-theme-setup/**`, `.agents/skills/ocx-theme-theming/**`, `.opencode/rules/sdk-family.md`, `.opencode/rules/rust-library.md`, `.agents/goals/would-be-issues-sdk-family.md` | 5 | INTEG, DOCS, CI, LORE | | merged |

```mermaid
graph TD
    accTitle: Pipeline waves of the ocx-sdk plan
    accDescr: The contract wave runs first. Six pipelines run in wave one. GEN waits on GATE, NET and BOOT and on the local E1 branch. IDIOM follows GEN. INTEG and DOCS follow IDIOM. FIN integrates everything.
    subgraph W0["Contract wave"]
        CW[CW scaffold, stubs, contract tests]
    end
    subgraph W1["Wave 1, parallel"]
        GATE[GATE regenerate gate, corpus]
        NET[NET https, manifest, archive, review]
        BOOT[BOOT options, discover, cache, hard]
        CI[CI gates, release workflow, review]
        SITE[SITE Starlight shell, docs gate]
        LORE[LORE family rule, local rule]
    end
    subgraph W2["Wave 2"]
        GEN[GEN regenerate from E1, API tests]
    end
    subgraph W3["Wave 3"]
        IDIOM[IDIOM session, retry]
    end
    subgraph W4["Wave 4, parallel"]
        INTEG[INTEG real-binary suites]
        DOCS[DOCS pages, examples]
    end
    subgraph W5["Wave 5"]
        FIN[FIN locks, grim, baseline, issues]
    end
    CW --> GATE & NET & BOOT & CI & SITE & LORE
    GATE --> GEN
    NET --> GEN
    BOOT --> GEN
    GEN --> IDIOM
    GEN --> INTEG
    GEN --> DOCS
    IDIOM --> INTEG
    IDIOM --> DOCS
    SITE --> DOCS
    INTEG --> FIN
    DOCS --> FIN
    CI --> FIN
    LORE --> FIN
```

**Critical path:** BOOT → GEN → IDIOM → INTEG → FIN (5 + 2 + 3 + 5 + 4 steps; GEN also waits on E1.1 to E1.8 committed locally, and FIN.2 on E1's branch pushed)

**Shippable after wave:** 5 — only after FIN.2. From GEN.1 on, plain `task sdkgen:check`
is red until FIN.2 records the pushed E1 commit, and `ci:lint` has no ratchet baseline
until FIN.2 captures it with the locks.

**Parallelization justification:** IDIOM holds session and retry although their files are
disjoint: each is one small step after a shared contract-test step, and a second worktree
costs a cold build for no gain on the critical path.

Pipelines and E1: GEN needs E1.1 to E1.8 committed on the E1 branch (it regenerates
from it). IDIOM, INTEG and DOCS need GEN. GATE, NET, BOOT, CI, SITE and LORE need nothing
from E1. FIN.2 needs E1's branch pushed. No pipeline needs a merge outside this repository.

## Implementation Steps

> **Contract-first TDD:** the contract wave commits stubs and contract tests; inside each
> step the work is Specify → Implement. Step feedback runs only the tests the step wrote
> or touched, with the narrowest command, never `task verify`.

Rules for every step:

- Read the ADR section the step cites before writing code; the ADR wins over this brief.
- A step that needs a file outside its pipeline's set returns `infeasible`.
- Run cargo with `--locked`; never commit `Cargo.lock`, `ocx.lock` or
  `clippy-warn-baseline.json` outside FIN. `site/pnpm-lock.yaml` belongs to SITE, the only
  pipeline that changes `site/package.json`.
- Before GEN, hand code and tests build no `*Args`; generated values come from `default()`
  on structs without required arguments, or from serde.
- Rust code follows rust-quality ERR-09, ERR-10, ERR-17, LINT-08, ARCH-15, TEST-12 and
  code-docs GRD-01, LEN-01, LEN-02, LNK-01, SRF-01 in every step; steps cite only extras.

### Contract wave

Before the wave, one `chore(plan):` commit on `hex/sdk-family-contract` holds the ADR, this
plan, the review files and the `discover_*` research files.

- [ ] **Step CW.1:** Render the conventions template
  - Files: `.gitignore`, `.copier-answers.yml`, `.github/ISSUE_TEMPLATE/config.yml`, `.github/ISSUE_TEMPLATE/report.yml`, `.github/renovate-local.json`, `.github/workflows/claude.yml`, `.github/workflows/deploy-site.yml`, `.github/workflows/issues.yml`, `.github/workflows/verify-basic.yml`, `.github/workflows/verify-deep.yml`, `.github/zizmor.yml`, `.gitleaks.toml`, `.pre-commit-config.yaml`, `AGENTS.md`, `CLAUDE.md`, `cliff.toml`, `renovate.json`, `taskfiles/baseline.taskfile.yml`, `.agents/skills/.gitattributes`, `.claude/rules/.gitattributes`, `.claude/skills/.gitattributes`, `.opencode/rules/.gitattributes`, `.opencode/skills/.gitattributes`
  - Covers: C-026
  - Details: Write `.gitignore` (`target/`, `.claude/state/`, `site/node_modules/`,
    `site/dist/`, `site/.astro/`). Render with `uvx --from copier==9.18.2 copier copy
    --defaults --data-file <answers.yml> --vcs-ref v0.3.7
    https://github.com/ocx-sh/conventions.git .` and the answer set of §1. Commit the
    rendered files as given. Acceptance: `.copier-answers.yml` shows `_commit: v0.3.7`;
    `git status --porcelain` is empty after the commit.
- [ ] **Step CW.2:** Cargo manifest, toolchain, lint and licence files
  - Files: `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`, `rustfmt.toml`, `clippy.toml`, `deny.toml`, `LICENSE`
  - Covers: C-002, C-028
  - Details: Package `ocx-sdk` 0.1.0, edition 2024, Apache-2.0 (copy `../ocx/LICENSE`),
    single-package workspace with `[workspace.lints]` and `[lints] workspace = true`.
    `unsafe_code = "deny"` with a comment naming the generated process-tree kill (ADR
    deviation LINT-07). Feature `bootstrap` (off) with the ADR D6 set as optional deps:
    `zip` under `cfg(windows)`, `tar` and `flate2` under `cfg(not(windows))`; the `zip`
    requirement resolves to 9.7.x on 1.88. Dev-deps `toml`, `tempfile`, `rustls` (server).
    Verify every version, feature name and MSRV on crates.io (DEP-01, DEP-02). Set
    `rust-version` per C-028; `[package.metadata.ocx-sdk]` with the S0 git record,
    `minimum-ocx` and `tested-ocx` `0.7.0`; `[package.metadata.docs.rs] all-features`.
    Toolchain 1.95.0 (TOOL-01). Rules LINT-01, LINT-04, LINT-07, LINT-09, LINT-14.
    Acceptance: `cargo tree -e normal --no-default-features --depth 1` lists `serde` and
    `serde_json` only; `cargo tree --features bootstrap --target x86_64-unknown-linux-gnu`
    shows no `zip`.
- [ ] **Step CW.3:** Generated module at S0, crate root, stubs and the bootstrap seam
  - Files: `src/generated/**`, `src/lib.rs`, `src/session.rs`, `src/retry.rs`, `src/bootstrap/**`, `src/conformance_tests.rs`, `tests/conformance/**`, `tests/fixtures/contract/**`
  - Covers: C-001, C-003, C-037
  - Details: Build `ocx_sdkgen` in a detached worktree `../ocx/.agents/worktrees/sdkgen-r0`
    at `origin/main` (S0) and run `cargo run --locked -p ocx_sdkgen -- --lang rust --out`
    into `src/generated/`; remove the worktree after. `src/lib.rs` per ADR D1 plus
    `#![doc = include_str!("../README.md")]`. Stub every public item of C-010 to C-013 and
    C-015 to C-023 with `unimplemented!()` bodies; `src/session.rs` holds a module doc only.
    Write the full `bootstrap::Error` enum of C-023 with a stub `Display`. Fix the
    crate-private seam between NET and BOOT: `http::Client::new(&Resolved)`,
    `manifest::fetch_row(&Client, &Resolved) -> Result<Row, Error>`,
    `manifest::download(&Client, &Row, &Path) -> Result<(), Error>`,
    `archive::extract_binary(&Path, ArchiveKind, &Path) -> Result<(), Error>`, with
    `Resolved` and `Row` as plain data. Vendor `crates/ocx_schema/contract/conformance` and
    `crates/ocx_schema/tests/golden/{reports,errors,cli}.json` at S0, each with a
    `PROVENANCE` file (commit, path, sha256 per file). Acceptance: `cargo check --locked
    --all-features --all-targets` exits 0.
- [ ] **Step CW.4:** Task skeleton, nextest profiles, tool bindings and installer
  - Files: `taskfile.yml`, `taskfiles/rust.taskfile.yml`, `taskfiles/sdkgen.taskfile.yml`, `taskfiles/test.taskfile.yml`, `taskfiles/docs.taskfile.yml`, `taskfiles/release.taskfile.yml`, `taskfiles/family.taskfile.yml`, `taskfiles/tools.taskfile.yml`, `.config/nextest.toml`, `ocx.toml`, `ocx.lock`, `grimoire.toml`, `scripts/install_tool.py`, `scripts/tests/test_install_tool.py`
  - Covers: C-027, C-033
  - Details: Root includes the seven taskfiles; `ci:lint`, `ci:test`, `ci:docs`, `ci:deep`,
    `ci:build` call the namespaced tasks of C-027 and C-033, each stubbed to fail with
    `not implemented`. Nextest: `default` excludes `binary(integration)`,
    `binary(bootstrap)` and `test(/::live::/)`; `integration` selects them; JUnit to
    `target/reports/junit/`. `[group.test.tools]`: `ocx` = newest
    `ocx.sh/ocx/cli:0.7.0-canary_<ts>` and `ocx-previous` = newest `0.6.x` build tag, both
    read from `ocx --remote index list ocx.sh/ocx/cli` at execution time;
    `ocx.sh/nextest-rs/cargo-nextest` exact; `ocx.sh/embarkstudios/cargo-deny` exact in
    `[group.lint.tools]`. Run `ocx lock`. Implement `test:binary BINDING=<name>`, which
    prints the binding's absolute binary path through `ocx package which` (flags verified
    with `--help` here). `install_tool.py` and `tools:install` fetch pinned
    `cargo-semver-checks` and `cargo-shear` archives into `target/tools/` and check sha256
    (GHA-PIN-05). Acceptance: `task --list` shows every task name; `task lock:check` exits
    0; `task test:binary BINDING=ocx` prints an existing file; `task tools:install` installs
    both tools; `test_install_tool.py` reds on a wrong sha256.
- [ ] **Step CW.5:** Bootstrap contract tests
  - Files: `src/bootstrap/tests_local.rs`, `src/bootstrap/tests_net.rs`, `tests/bootstrap.rs`, `tests/bootstrap_net.rs`, `tests/bootstrap_parity.rs`, `tests/support/**`
  - Covers: C-015, C-016, C-017, C-018, C-019, C-020, C-021, C-022, C-023, C-024, C-039, C-040, C-041, S-002, S-003, S-008, S-014
  - Details: Write the tests from the ADR contracts, not from the stubs, under the ADR's
    test names. Fake binaries are shell shims written at test time, answering
    `--format json version` with a contract map built from the generated `contract`
    constants; they are `cfg(unix)`. Support helpers (TLS server, archive builder) are
    stubs. Acceptance: `cargo test --locked --features bootstrap --no-run` compiles;
    `cargo nextest run --features bootstrap` fails each new test on `not implemented`.
- [ ] **Step CW.6:** Integration, docs and conformance contract tests
  - Files: `tests/integration.rs`, `tests/docs.rs`, `src/conformance_tests.rs`
  - Covers: C-031, C-033, C-037, S-001, S-006
  - Details: As CW.5. No test builds an `*Args` with a required argument; INTEG adds those
    after GEN. Acceptance: `cargo test --locked --all-features --no-run` compiles; `cargo
    nextest run --all-features` fails each new test on `not implemented`.
- [ ] **Step CW.7:** Docs inventory and page stubs
  - Files: `.agents/research/docs_inventory_rust.md`, `docs/index.md`, `docs/guide/quickstart.md`, `docs/guide/bootstrap.md`, `docs/guide/session-config.md`, `docs/guide/errors-and-retry.md`, `docs/guide/reproducible-ci.md`, `docs/guide/troubleshooting.md`, `docs/reference/api.md`, `docs/concepts/layers.md`, `README.md`
  - Covers: C-030
  - Details: Run the `docs-plan` skill with `discover_docs_and_lore.md` A4 as input; write
    its inventory and coverage table. Seed each page with its declaration comment (types
    and tiers of A4), one H1 and one purpose sentence. `README.md` gets one H1 and the
    install line. Acceptance: `python3
    .claude/skills/docs-quality-reference/checks/doc_declaration.py --root .` exits 0.
- [ ] **Step CW.8:** Measure the generated lint backlog
  - Files: `.agents/research/measure_generated_lints.md`
  - Covers: C-027
  - Details: Run `cargo clippy --all-targets --all-features --message-format=json --
    -W clippy::pedantic` plus the LINT-05 list; count per code, split `generated:<code>`
    and `<code>`. This is the input to E1.7. Acceptance: the file lists every code with a
    count and three example locations.

Check: `cargo check --locked --all-features --all-targets` exits 0 at the wave's tip.

### Pipeline steps

#### GATE: regenerate gate and conformance

- [ ] **Step GATE.1:** Regenerate-and-diff gate in three source modes
  - Files: `taskfiles/sdkgen.taskfile.yml`, `scripts/sdkgen_check.py`, `scripts/tests/test_sdkgen_check.py`, `scripts/tests/fixtures/sdkgen/**`
  - Covers: C-003, C-036, S-010
  - Details: `sdkgen:generate` and `sdkgen:check` read the record from `Cargo.toml`; git
    mode builds with `cargo install --git ... --rev <sha> --locked --root target/sdkgen`;
    OCI mode runs `ocx package exec <ref> -- ocx-sdkgen` and compares the digest with
    `ocx.lock`; `SDKGEN_SOURCE` overrides with a local checkout. Generate into an empty
    temp dir, `diff -r` against `src/generated/`. Acceptance: tests
    `sdkgen_check_reds_on_one_byte_edit`, `sdkgen_check_reds_on_extra_file`,
    `sdkgen_check_refuses_digest_unequal_to_lock`, `sdkgen_check_parses_git_record` (a
    short or missing sha is refused) and `sdkgen_source_overrides_record` pass; `task
    sdkgen:check` is green at S0.
- [ ] **Step GATE.2:** Conformance harness and corpus provenance
  - Files: `src/conformance_tests.rs`, `scripts/corpus_check.py`, `taskfiles/sdkgen.taskfile.yml`
  - Covers: C-037
  - Details: Port `../ocx/crates/ocx_sdkgen/tests/{conformance,spawn_conformance}.rs` into
    the in-crate module; corpus root per C-037. `sdkgen:corpus-check` compares the vendored
    files with `PROVENANCE` and with the recorded commit, or with `$SDKGEN_CORPUS`.
    Acceptance: `cargo nextest run -E 'test(conformance)'` passes the floors; a removed
    case file reds `task sdkgen:corpus-check`.
- [ ] **Step GATE.3:** Additive proof
  - Files: `scripts/additive_contract.py`, `scripts/tests/test_additive_contract.py`, `taskfiles/sdkgen.taskfile.yml`, `tests/fixtures/contract/**`
  - Covers: S-007
  - Details: `sdkgen:additive-proof` writes a contract dir from the vendored base with one
    optional report field and one optional flag added, regenerates into a temp copy of
    the crate with `--contract`, and runs `cargo semver-checks check-release
    --all-features --baseline-root .` (tool from `task tools:install`). A negative control
    adds a required positional and must report a break (TEST-12). The additive case is an
    expected failure while `src/generated/commands.rs` has public argument fields (S0); the
    test asserts the reported break names an added public field. Acceptance: `python3 -m
    unittest scripts/tests/test_additive_contract.py` passes at S0, the additive case
    reported as an expected failure with that reason and the negative control red.

#### NET: HTTPS, manifest and archive (feature `bootstrap`)

- [ ] **Step NET.1:** HTTPS client and proxy
  - Files: `src/bootstrap/http.rs`, `src/bootstrap/tests_net.rs`
  - Covers: C-019, C-040
  - Details: `ureq` with rustls, one provider, platform verifier; a CA bundle replaces the
    store. `https_only(true)` and `max_redirects(5)` set explicitly. The proxy is built
    from the `Options` snapshot per C-040; ureq never reads the process environment;
    `socks` schemes give `Error::Proxy`. Rules SEC family. Acceptance: unit tests for
    variable precedence, `NO_PROXY`, the `socks` refusal and `http` refusal pass under
    `cargo nextest run --features bootstrap --lib -E 'test(tests_net)'`.
- [ ] **Step NET.2:** Manifest and download
  - Files: `src/bootstrap/manifest.rs`, `src/bootstrap/tests_net.rs`
  - Covers: C-019
  - Details: `<64 hex>.json` snapshot digest; row by version and target; mirror URL form;
    caps 1 MiB and 256 MiB; three transport retries at 1 s and 2 s through an injectable
    wait. Manifest shape from `research_bootstrap_surface.md`. Acceptance: unit tests for
    each refusal, the snapshot digest and the retry schedule pass.
- [ ] **Step NET.3:** Archive extraction
  - Files: `src/bootstrap/archive.rs`, `src/bootstrap/tests_net.rs`
  - Covers: C-020
  - Details: `tar` entry iteration with exact path and `is_file()`, never `unpack`; `zip`
    through `ZipArchive`, never `extract()` or `ZipStreamReader`; `Read::take` at 512 MiB
    with a crate-private cap parameter for tests; mode `0o755` on Unix. Re-check the `tar`
    floor (0.4.45) at implementation time. Acceptance: unit tests over in-memory archives
    pass for zero and two matches, a symlink and a directory named `ocx`, and an entry over
    a small test cap (`TooLarge`).
- [ ] **Step NET.4:** Fixture TLS server, test CA and network suite
  - Files: `tests/support/**`, `tests/fixtures/dist/**`, `tests/bootstrap_net.rs`
  - Covers: C-019, C-023
  - Details: std `TcpListener` plus rustls server; a test CA and leaf certificate
    generated at test time; an archive builder
    for `.tar.gz` and `.zip`. Cases: manifest over TLS with the test CA, mirror, pinned
    snapshot, checksum mismatch, `http` refusal, redirect to `http` refused. Acceptance:
    `cargo nextest run --features bootstrap --test bootstrap_net` passes.

#### BOOT: options, discover, cache and ensure (feature `bootstrap`)

- [ ] **Step BOOT.1:** Options, environment snapshot, version and target
  - Files: `src/bootstrap/mod.rs`, `src/bootstrap/options.rs`, `src/bootstrap/version.rs`, `src/bootstrap/target.rs`, `src/bootstrap/tests_local.rs`
  - Covers: C-015, C-018
  - Details: Resolution order explicit, then `OCX_INSTALL_*`, then default; ignored knobs
    accepted. Core `X.Y.Z` compare, pre-release and build ignored. Target map with msvc
    standing in for gnullvm. Acceptance: unit tests for each knob, the ignored set, and
    version compare edge cases pass under `cargo nextest run --features bootstrap --lib -E
    'test(tests_local)'`.
- [ ] **Step BOOT.2:** Discover, acceptance and contract-map match
  - Files: `src/bootstrap/discover.rs`, `src/bootstrap/found.rs`, `src/bootstrap/tests_local.rs`
  - Covers: C-016, C-018, C-022, C-039
  - Details: Pin, then first `ocx[.exe]` on `PATH`, then cache newest first; candidates
    made absolute; a `.bat` or `.cmd` pin rejected without a spawn. Acceptance by
    `Ocx::new` plus `handshake()` plus C-039. `PinRejected` at once, other rejects
    skipped, `NotFound` lists each path and reason. Never a network call. Acceptance:
    unit tests with test-time shims (matching map, one changed version, one missing
    command) and non-binaries pass; `discover_never_connects` passes; the mismatch reason
    names subject, expected and found.
- [ ] **Step BOOT.3:** Cache layout and install rules
  - Files: `src/bootstrap/cache.rs`, `src/bootstrap/tests_local.rs`
  - Covers: C-021, C-024, C-041
  - Details: Per-OS root lookup; the seven rules of C-041 (STATE-1, STATE-4); spawn and
    rename go through crate-private function parameters so tests inject `ETXTBSY` and
    access-denied errors. Version charset check; refuse a symlinked or group- or
    world-writable root. Acceptance: unit tests for each refusal, the lost-race reuse, the
    rename aside, `force`, the injected `ETXTBSY` and access-denied retries, and an
    8-thread install that leaves one directory, all pass.
- [ ] **Step BOOT.4:** Ensure, errors and CA hand-off
  - Files: `src/bootstrap/ensure.rs`, `src/bootstrap/error.rs`, `src/bootstrap/found.rs`, `src/bootstrap/tests_local.rs`
  - Covers: C-017, C-022, C-023
  - Details: `ensure` per C-017 over the NET seam; `Found::into_ocx` reuses the handshake
    and adds `OCX_EXTRA_CA_CERTS` when a bundle was used and the snapshot lacks it. `Error`
    with hand `Display` naming URL or path and the next action, `source()` chains
    (UX-TEXT-01 to UX-TEXT-04). Acceptance: unit tests for the download-version choice and
    `Display` text pass.
- [ ] **Step BOOT.5:** Installer parity and variable boundary
  - Files: `tests/fixtures/www-setup-knobs.toml`, `tests/bootstrap_parity.rs`
  - Covers: C-015, C-024, C-040, S-003
  - Details: The knob list of `../www-setup` and the Python SDK gaps
    (`research_bootstrap_surface.md` parity matrix) as data, plus the six proxy variables
    as honoured. A test maps each knob to honoured, ignored-by-design or session.
    `bootstrap_reads_only_its_variables` scans the snapshot reads against `OCX_BINARY_PIN`,
    `PATH`, `OCX_INSTALL_*` and the proxy variables. Acceptance: both tests pass; a knob
    added to the file without a mapping reds the parity test.

#### CI: gates and release tooling

- [ ] **Step CI.1:** Rust lint tasks and the ratchet
  - Files: `taskfiles/rust.taskfile.yml`, `scripts/clippy_ratchet.py`, `scripts/tests/test_clippy_ratchet.py`, `scripts/tests/fixtures/ci/**`, `rustfmt.toml`, `clippy.toml`, `deny.toml`
  - Covers: C-027
  - Details: Tasks of C-027; the ratchet is a second clippy run without `-D warnings`
    (LINT-15, LINT-16) keyed `generated:<code>` and `<code>`. `rust:semver` runs with
    `--all-features`, baseline per ADR D8, and skips with a printed reason when the
    baseline lacks the crate. `cargo deny check advisories` only in `ci:deep` (CI-07).
    Acceptance: the ratchet tests red on a per-code rise and on a generated rise masked by
    a hand fall; `task rust:semver` prints its skip reason on this branch.
- [ ] **Step CI.2:** MSRV and package tasks
  - Files: `taskfiles/rust.taskfile.yml`, `scripts/msrv_unlocked.sh`
  - Covers: C-028, C-042
  - Details: `rust:msrv` installs the declared toolchain and builds `--all-features
    --locked`. `rust:msrv-unlocked` runs `scripts/msrv_unlocked.sh` per C-042.
    `rust:package` runs `cargo package --locked` and `cargo publish --dry-run --locked`.
    Acceptance: `task rust:msrv`, `task rust:msrv-unlocked` and `task rust:package` exit 0;
    `shellcheck scripts/msrv_unlocked.sh` is clean.
- [ ] **Step CI.3:** Family checks
  - Files: `taskfiles/family.taskfile.yml`, `scripts/family_check.py`, `scripts/tests/test_family_check.py`, `scripts/tests/fixtures/ci/**`
  - Covers: C-002, C-032
  - Details: One check per C-032 case, each with a red fixture. Clause 10 compares
    `cargo tree -e normal --no-default-features --depth 1` with the allowlist. Acceptance:
    `python3 -m unittest scripts/tests/test_family_check.py` passes; `task family:check` is
    green on the tree.
- [ ] **Step CI.4:** Root tasks and the release workflow
  - Files: `taskfile.yml`, `taskfiles/release.taskfile.yml`, `.github/workflows/release.yml`, `scripts/tests/test_release_workflow.py`
  - Covers: C-027, C-029, S-009, S-013
  - Details: Fill `verify`, `ci:lint`, `ci:test` (adds `rust:msrv`, `rust:msrv-unlocked`),
    `ci:docs`, `ci:deep` (unit, conformance, bootstrap, registry-free integration, additive
    proof, advisories), `ci:build`. Repo hooks `release:bump-files`, `release:validate`,
    `release:verify`. `release.yml` per C-029; it assumes the trusted publisher the owner
    registers after the token publish (E7). Rules GHA-TOK-01, GHA-TOK-05, GHA-PIN-01,
    GHA-SEC-09, GHA-FLOW-09, GHA-FLOW-12, REL-05, REL-06, CI-04, CI-05. Acceptance: `task
    workflows:lint` is clean; the workflow shape test passes.
- [ ] **Step CI.5:** Windows local run script
  - Files: `scripts/wintest.sh`
  - Covers: C-033
  - Details: Read the Windows staging path from `OCX_WINTEST_DIR`; exit 2 with usage when
    it is unset. When `cmd.exe` is not on `PATH`, print `skipped: cmd.exe not found` and
    exit 0. Otherwise stage the tree, fetch the Windows build of the `ocx` binding, run
    `cargo nextest run --locked --all-features` through `cmd.exe /c` from the staged cwd,
    print a summary and exit non-zero on failure. Acceptance: `env PATH=/usr/bin:/bin
    OCX_WINTEST_DIR='C:\x' bash scripts/wintest.sh` prints the skip line and exits 0;
    `shellcheck scripts/wintest.sh` is clean. The real run is X2.

#### SITE: docs site shell and docs gate

- [ ] **Step SITE.1:** Starlight shell and `docs:build`
  - Files: `site/package.json`, `site/pnpm-lock.yaml`, `site/astro.config.mjs`, `site/pnpm-workspace.yaml`, `site/tsconfig.json`, `site/src/**`, `site/scripts/**`, `site/patches/**`, `taskfiles/docs.taskfile.yml`
  - Covers: C-030, S-011
  - Details: Model on `../ocx-sdk-python/site` without `starlight-pydocs`: base
    `/integrations/rust/`, `trailingSlash: 'always'`, `ocxTheme()`, sidebar groups Home,
    Start, Guides, Concepts, Reference, Shiki `langAlias` for `rust-run` and
    `rust-no-run`, `gen-content.mjs` copying `docs/`. Exact pins verified current. The
    theme claim patch carries a `shortcut:` comment naming E5. Define `docs:build` (pnpm
    install from the lock, `astro build`). Acceptance: `task docs:build` writes
    `site/dist/index.html`; `ocx-site check --dist site/dist` exits 0.
- [ ] **Step SITE.2:** Docs gate and example binding
  - Files: `taskfiles/docs.taskfile.yml`, `scripts/doc_examples_rs.py`, `scripts/tests/test_doc_examples_rs.py`
  - Covers: C-030, C-031
  - Details: `docs:check` runs the docs-quality scripts in rule order (DOC-TYPE-01,
    DOC-PLAIN-02, DOC-EX-01, DOC-EX-02, DOC-NAV-07, DOC-OBS-01), markdownlint pinned, and
    `ocx-site check`; `docs:examples` runs the wrapper with `--tests tests/docs` and
    `cargo nextest run --test docs`. Acceptance: a stub page without a declaration reds
    `task docs:check`; the wrapper tests red on a fence without a key, a key without a
    test file, and a module without a fence.
- [ ] **Step SITE.3:** Accessibility gate
  - Files: `site/a11y/**`, `taskfiles/docs.taskfile.yml`
  - Covers: C-030
  - Details: ux-quality UX-VERIFY-07 requires gate steps 3 and 4 on rendered pages. No
    rule asks for the Python SDK's Lighthouse budget, and UX-VERIFY-24 bars a Lighthouse
    score as evidence, so it is not ported. `docs:a11y` serves `site/dist` and runs the
    ux-quality gate steps 1 to 4 at the pinned tool versions; `routes.txt`, `states.json`,
    `matrix.json` and `a11y-baseline.json` follow `verification.md` Setup. Acceptance:
    `task docs:a11y` exits 0 on the stub site; gate step 5 (`--red-demo`) goes red.

#### LORE: family rule and repo-local rule

- [ ] **Step LORE.1:** The `sdk-family` rule and bundle
  - Files: `lore/rules/sdk-family.md`, `lore/bundles/sdk-family-essentials.toml`, `lore/docs/sdk-family.md`, `lore/docs/sdk-family-essentials.md`
  - Covers: C-034, S-012
  - Details: Always-on rule, no `paths:`, about 60 body lines; one row per clause of the
    discussion with ids and checks of `discover_docs_and_lore.md` B7; check names are task
    names, never sibling paths. Rows with `review` or `none yet` say `unverified: reading
    heuristic`. Acceptance: `python3
    ../grimoire-lore/.claude/skills/research-lang/scripts/check-artifacts.py --forbid
    "$HOME" --forbid .agents/research lore/rules/sdk-family.md` exits 0; `prose.py`
    reports nothing on the rule.
- [ ] **Step LORE.2:** The reference skill
  - Files: `lore/skills/sdk-family-reference/**`, `lore/docs/sdk-family-reference.md`, `lore/publish.toml`
  - Covers: C-034
  - Details: `SKILL.md` routing table; `contract.md` (rationale and verification block per
    clause), `languages.md` (Rust section = ADR D10 table; Python and Java notes),
    `gates.md` (copy-ready commands). `lore/publish.toml` holds the three entries at
    0.1.0 in `../grimoire-lore` form. Acceptance: `check-artifacts.py --forbid "$HOME"
    --forbid .agents/research lore/skills/sdk-family-reference` exits 0.
- [ ] **Step LORE.3:** Deviation rule and agent map
  - Files: `agent-config/rust-library.md`, `AGENTS.md`
  - Covers: C-035
  - Details: One row per ADR `## Architectural deviations` row with reason. `AGENTS.md`:
    repo map, `src/generated/` never edited, verify commands, where tests live.
    Acceptance: every deviation row of the ADR appears (a grep over the rule ids passes);
    `prose.py` on `AGENTS.md` reports nothing.

#### GEN: generated module on the E1 API

- [ ] **Step GEN.1:** Regenerate from the E1 branch
  - Files: `src/generated/**`
  - Covers: C-003, C-004, C-005
  - Details: Precondition: E1.1 to E1.8 committed in
    `../ocx/.agents/worktrees/sdkgen-additive-canary`. Run `SDKGEN_SOURCE=<that worktree>
    task sdkgen:generate`. Acceptance: `SDKGEN_SOURCE=<worktree> task sdkgen:check` is
    green; `cargo check --locked --all-features --all-targets` exits 0; `cargo nextest run
    --features bootstrap --lib -E 'test(tests_local) | test(tests_net)'` and `--test
    bootstrap_net` still pass.
- [ ] **Step GEN.2:** External API tests, timeout and crate root docs
  - Files: `tests/api.rs`, `src/lib.rs`, `src/conformance_tests.rs`
  - Covers: C-001, C-004, C-005, C-025, C-038, S-007
  - Details: `tests/api.rs` per ADR D2 proof; `root_names_are_disjoint_from_hand_modules`
    scans `src/generated/lib.rs` and its glob re-exports; `Limits::default().timeout` is
    `None`; `timeout_kills_the_process_tree` (`cfg(unix)`) runs a test-time shim that
    starts a sleeping grandchild, sets `timeout = Some(100ms)`, expects `TimedOut` within
    2 s and asserts the grandchild is gone. `compile_fail` doctests on `src/lib.rs` for
    `wire::Argv`, a struct literal and `PackageAttestArgs::new()` without its arguments;
    `#![doc(html_playground_url)]` (DOC-EX-30). Acceptance: these tests pass; `cargo test
    --doc` shows the three `compile_fail` cases; `python3 -m unittest
    scripts/tests/test_additive_contract.py` passes with no expected failure left.

#### IDIOM: session and retry

- [ ] **Step IDIOM.1:** Session and retry contract tests, session stub
  - Files: `src/session.rs`, `src/session/tests.rs`, `src/retry/tests.rs`
  - Covers: C-006, C-007, C-008, C-010, C-011, C-012, C-013, C-014, S-004, S-005
  - Details: Stub `Session` per C-006 over the generated `EnvName`. Write the tests from
    the ADR contracts under the ADR's test names. Errors carry their command
    (`Error::Exited { command, .. }`, `doc.command`), never a caller string. The C-013
    cancel test asserts a 250 ms bound for the 50 ms contract. Acceptance: `cargo test
    --locked --no-run` compiles; the new tests fail on `not implemented`.
- [ ] **Step IDIOM.2:** Session
  - Files: `src/session.rs`, `src/session/tests.rs`
  - Covers: C-006, C-007, C-008
  - Details: Ordered `(OsString, OsString, redact)` list; `var` and `secret` per C-006;
    `apply` calls `Ocx::with_env` in order; `Debug` redacts per C-008; no `Display`.
    Acceptance: `cargo nextest run -E 'test(session)'` passes
    `session_names_are_public_env_vars`, the apply-order and redaction tests.
- [ ] **Step IDIOM.3:** Retry
  - Files: `src/retry.rs`, `src/retry/tests.rs`
  - Covers: C-010, C-011, C-012, C-013, C-014, S-004, S-005
  - Details: Policy defaults and setters per C-010; `is_retryable` per C-011;
    `should_retry` and `run` per C-012 over the generated `contract::{COMMANDS, MUTATING,
    PASSTHROUGH}`; delay with full jitter from `RandomState::new().build_hasher().finish()`,
    no input hashed, reduced to a fraction by division, commented as not cryptographic and
    not documented as uniform; waits by `std::thread::park_timeout` in slices,
    cancel-aware (LINT-09 bans `sleep`). Acceptance: `retry_retries_retryable_until_success`,
    `retry_mutating_needs_opt_in`, `retry_never_retries_passthrough`, the delay-bound, the
    cancel, the `TimedOut`-not-retryable and the command-membership tests pass.

#### INTEG: real-binary suites

- [ ] **Step INTEG.1:** Binding resolver, registry and test tasks
  - Files: `taskfiles/test.taskfile.yml`, `.config/nextest.toml`
  - Covers: C-033, S-009
  - Details: Implement `test:unit`, `test:conformance`, `test:bootstrap`, `test:docs`,
    `test:integration` per C-033, resolving bindings through CW.4's `test:binary`;
    `registry:2` pinned by digest (GHA-PIN-04). Acceptance: `task test:integration` runs
    once per binding; a run without the task panics with the named message.
- [ ] **Step INTEG.2:** Accept path
  - Files: `tests/integration.rs`, `tests/integration/**`
  - Covers: S-001, C-033
  - Details: `discover_runs_a_command` with `OCX_BINARY_PIN` exported by the task;
    `BinaryNotFound` by re-running the test binary with `PATH` emptied and the pin unset.
    Acceptance: `task test:integration` passes both for the accept binding.
- [ ] **Step INTEG.3:** Registry round trip, child environment, handshake reuse
  - Files: `tests/integration.rs`, `tests/integration/**`
  - Covers: C-007, C-009, C-033, S-003
  - Details: Push and pull a tiny package on `localhost:5000` through `new` and setters. A
    test-time Unix shim on `OCX_BINARY_PIN` logs each invocation and environment.
    It proves `session_apply_sets_offline_and_frozen`, one `version` call per handshake
    across clones, and a stdin secret absent from argv. Acceptance: the three tests pass
    on Linux; Windows skips them by `cfg(unix)`.
- [ ] **Step INTEG.4:** Refuse path
  - Files: `tests/integration.rs`
  - Covers: S-006
  - Details: With `OCX_SDK_TEST_EXPECT=refuse`, every probe command returns
    `ContractMismatch` or `Unsupported` before running. Acceptance:
    `older_binding_is_refused` passes for `ocx-previous`.
- [ ] **Step INTEG.5:** Bootstrap end-to-end suite
  - Files: `tests/bootstrap.rs`
  - Covers: C-017, C-019, C-021, C-039, C-041, S-002, S-008, S-014
  - Details: Archives built around `OCX_SDK_TEST_BINARY` with NET.4's support code.
    Cases: `ensure_downloads_and_caches` (manifest, mirror, pinned snapshot), checksum
    mismatch, `http` refusal, `concurrent_ensure_shares_one_install` (8 threads plus two
    processes by re-running the test binary), `skewed_path_binary_is_skipped`.
    `ci:deep` runs it on Windows. Acceptance: `OCX_SDK_TEST_BINARY=$(task test:binary
    BINDING=ocx) cargo nextest run --features bootstrap --profile integration --test
    bootstrap` passes.

#### DOCS: pages and examples

- [ ] **Step DOCS.1:** Landing, quickstart and README
  - Files: `docs/index.md`, `docs/guide/quickstart.md`, `README.md`, `tests/docs.rs`, `tests/docs/**`
  - Covers: C-030, C-031, S-011
  - Details: Landing and tutorial contracts (DOC-TYPE-10 to DOC-TYPE-13, DOC-DISC-16,
    DOC-DISC-17); every runnable fence `rust-run` bound by `// doc: <slug>` (DOC-EX-01,
    DOC-EX-02, DOC-EX-20). Acceptance: `task docs:check` and `task docs:examples` pass for
    these pages.
- [ ] **Step DOCS.2:** Bootstrap and session how-tos
  - Files: `docs/guide/bootstrap.md`, `docs/guide/session-config.md`, `tests/docs/**`
  - Covers: C-030, C-031
  - Details: Goal before the first `##` (DOC-TYPE-22), closing `See also`; session names
    through `env::` constants; the `bootstrap` build requirement (C toolchain for
    `aws-lc-rs`); examples bound as in DOCS.1. Acceptance: as DOCS.1.
- [ ] **Step DOCS.3:** Errors, retry and CI how-tos
  - Files: `docs/guide/errors-and-retry.md`, `docs/guide/reproducible-ci.md`, `tests/docs/**`
  - Covers: C-030, C-031
  - Details: Branch on exit code and slug; retry only `retryable`; the command comes from
    the error; pin `ocx` by tag. Acceptance: as DOCS.1.
- [ ] **Step DOCS.4:** Reference, concepts, troubleshooting, changelog
  - Files: `docs/reference/api.md`, `docs/concepts/layers.md`, `docs/guide/troubleshooting.md`, `CHANGELOG.md`
  - Covers: C-030
  - Details: Reference links docs.rs, lists features, read variables (proxy included) and
    the test-fixture route (reports by `serde_json`, a fake `ocx` binary) (DOC-TYPE-04);
    troubleshooting entries `Error:` (DOC-TYPE-08); changelog in Keep a Changelog form with
    the sdkgen record (ADR D8). Acceptance: `task docs:check` and `task docs:build` pass for
    the whole tree.
- [ ] **Step DOCS.5:** Draft of the `ocx` website page
  - Files: `.agents/drafts/ocx-website-integration-rust.mdx`
  - Covers: C-030
  - Details: Shape of `discover_docs_and_lore.md` A2 items 1 to 3: page text, sidebar line
    and `integration/index.md` lines, 40 to 60 lines, `{/* */}` declarations. Acceptance:
    `doc_declaration.py` and `prose.py` pass on the file when pointed at it.

#### FIN: integration, locks and would-be issues

- [ ] **Step FIN.1:** Install the family rule, the local rule and the theme bundle
  - Files: `grimoire.toml`, `grimoire.lock`, `agent-config/sdk-family.md`, `.claude/rules/sdk-family.md`, `.claude/rules/rust-library.md`, `.claude/skills/sdk-family-reference/**`, `.claude/skills/ocx-theme-components/**`, `.claude/skills/ocx-theme-deploy/**`, `.claude/skills/ocx-theme-icons/**`, `.claude/skills/ocx-theme-quality/**`, `.claude/skills/ocx-theme-setup/**`, `.claude/skills/ocx-theme-theming/**`, `.agents/skills/sdk-family-reference/**`, `.agents/skills/ocx-theme-components/**`, `.agents/skills/ocx-theme-deploy/**`, `.agents/skills/ocx-theme-icons/**`, `.agents/skills/ocx-theme-quality/**`, `.agents/skills/ocx-theme-setup/**`, `.agents/skills/ocx-theme-theming/**`, `.opencode/rules/sdk-family.md`, `.opencode/rules/rust-library.md`
  - Covers: C-034, C-035
  - Details: Add `ocx-theme` to `[bundles]`; path sources `sdk-family`,
    `sdk-family-reference`, `rust-library`; `grim install`. If the rule's `grim.requires`
    pointer does not resolve as a path source (it does not: grim refuses a relative `requires` in a path source), install `agent-config/sdk-family.md`, a copy of the lore rule without that pointer, and the skill as two path sources. Acceptance:
    `task grim:check` exits 0; the installed rule equals `lore/rules/sdk-family.md`.
- [ ] **Step FIN.2:** Record the pushed E1 commit and refresh hub files
  - Files: `Cargo.toml`, `Cargo.lock`, `ocx.lock`, `clippy-warn-baseline.json`
  - Covers: C-036, C-027
  - Details: Precondition: E1's branch pushed. Record `git+https://github.com/ocx-sh/ocx@<E1
    tip>`; refresh locks minimally; capture the ratchet baseline (LINT-16, LINT-19: a code
    above 500 gets a would-be issue). Acceptance: plain `task sdkgen:check` and `task
    ci:lint` are green.
- [ ] **Step FIN.3:** Real baseline check with the canary pin
  - Files: `ocx.toml`, `test/ocx.toml`
  - Covers: C-026
  - Details: Run `task baseline:check`, `task lock:check`, `task grim:check`, `task
    secrets`, `task workflows:lint`. Expected to pass (`REF` accepts the canary suffix).
    If the canary pin fails, move the `ocx.sh/ocx/cli` bindings to `test/ocx.toml`, point
    the resolver there, and add a would-be issue for `../conventions`. Acceptance: all five
    exit 0.
- [ ] **Step FIN.4:** Would-be issues draft
  - Files: `.agents/goals/would-be-issues-sdk-family.md`
  - Covers: C-034
  - Details: One ready-to-paste entry each for E3, E4, E5, E6, the `cargo-semver-checks`
    and `cargo-shear` index packages, the R4 follow-ups (`ic-sdkgen-kept-required`, the
    `cli.json` mutating marker), X1 unless its preconditions hold now, and any FIN.2 or
    FIN.3 finding: target repo, title, body with exact file contents or paths. The
    meta-orchestrator copies them into the goal file. Acceptance: each entry names a
    repository, a file list and an acceptance line.

### Integration and review

- [ ] All pipelines merged; FIN holds every hub-file refresh
- [ ] Integration gate: `task verify`, then push, open the PR as draft, `basic-gate` green,
      `gh workflow run verify-deep.yml --ref hex/sdk-family-contract` green on three OS
- [ ] `/hex-review` over the landed range
- [ ] PR flipped to ready; the merge stays the owner's

## External acts

Run by the meta-orchestrator, not by `/hex-execute`. Each act names the in-repo step that
waits on it.

### E1 `ocx-sh/ocx`: generator batch, canary route, corpus in the package

Grant: "allow to merge the release of sdkgen to ocx main" (goal D2: one branch, one PR, its
merge). Branch `hex/sdkgen-additive-canary`, worktree
`../ocx/.agents/worktrees/sdkgen-additive-canary` from `origin/main`. Verify with `task
verify:scoped --force` in that worktree, then `task verify:mark`. Waiting: GEN.1 (E1.1 to
E1.8 local), FIN.2 (branch pushed).

1. E1.1 Argument structs per ADR D2 B: private fields; `new` with one parameter per
   required argument in contract order; one `with_<field>` per optional argument;
   `Default` and a no-parameter `new()` only when nothing is required; no
   `#[non_exhaustive]`. Accept: `cargo test -p ocx_sdkgen` with new emit unit tests and
   the refreshed golden.
2. E1.2 Non-exhaustive outputs per ADR C-005 (`struct_type`, `EnvVar`, templates).
   Accept: as E1.1.
3. E1.3 Narrower surface per `ic-sdkgen-surface`; the item-level `#[allow]` on
   `parent_environment` survives. Accept: `cargo test -p ocx_sdkgen`.
4. E1.4 `Limits::timeout`, `Error::TimedOut` and the process-tree kill per
   `ic-sdkgen-timeout`: own process group on Unix, kill-on-close Job Object on Windows,
   FFI declared in the generated code with `// SAFETY:` comments. Accept: a `sdk_rust.rs`
   test with a sleeping `fake_ocx.sh` returns `TimedOut`; a cancel whose child sleeps in a
   grandchild leaves no process and closes stdout.
5. E1.5 Command traits per `ic-sdkgen-command-traits`: `contract::PASSTHROUGH` from the
   IR's command mode, `contract::MUTATING` from a generator-owned table checked against
   `cli.json` paths, `command: &'static str` on `Error::Exited`. Accept: a generator test
   lists `exec` and `launcher exec` as passthrough and `package push` as mutating, every
   entry in `COMMANDS`; a failed call's `Exited` carries its command words.
6. E1.6 Environment name constants per `ic-sdkgen-env-names`: one `EnvName` constant per
   public variable, one `EnvPattern` per `{…}` name with `fill`. Accept: a generator test
   finds a constant for every `env::PUBLIC` entry.
7. E1.7 Lint-clean emit per `.agents/research/measure_generated_lints.md` (CW.8) and the
   `env::PUBLIC` doc fix. Accept: the golden compiled under pedantic shows the measured
   codes at zero.
8. E1.8 External-crate compile test: a `publish = false` crate exposing the golden by
   `#[path]`, with a test using `new` and setters and `compile_fail` doctests;
   `BUILD.bazel` beside it. Accept: `cargo test -p <that crate>`.
9. E1.9 Golden at the SDK floor per `ic-sdkgen-msrv`: one CI job checks the E1.8 crate
   with the 1.88 toolchain. Accept: the job is green on the branch.
10. E1.10 N2 exception row in `.claude/artifacts/adr_ocx_interface_contract.md` per
    `ic-adr-n2-bootstrap`. Accept: the row is present; `task claude:tests` passes.
11. E1.11 Corpus in the package: `sdkgen:package` copies the conformance dir to
    `content/share/conformance`; `packaging/sdkgen/metadata.json` gains
    `SDKGEN_CORPUS`. Accept: `task release:sdkgen:dry-run` lists `share/conformance`.
12. E1.12 Canary route: `release.yml` `post-sdkgen` on release or canary track (`needs:
    [plan, publish]`, `!cancelled()`), an announce step for `ocx/sdkgen`; invert the two
    guards in `.claude/tests/test_workflows.py`; update `workflow-release.md`,
    `subsystem-ci.md`, the `release.yml` header; `prune.yml` keeps three sdkgen canaries.
    Accept: `task release:sdkgen:check`; `python -m pytest .claude/tests/test_workflows.py`.
13. E1.13 Blocking check before merge: read what `ocx package push --cascade` writes for a
    `0.7.0-canary_<ts>` tag. If it can touch `0.7.0`, `0.7`, `0` or `latest`, push without
    `--cascade` on canary and run `cascade repair` as `release.yml` does. Accept: the
    finding with source lines in the PR body.
14. E1.14 Land: signed commits, push, PR, CI green, merge after E2 by the owner-granted
    admin path, rebase merge only (ruleset: signatures, one approval). Watch `canary.yml`
    start `release.yml` dev; dispatching `release.yml` by hand is not granted, so a run
    that does not start becomes an owner action. Accept: `ghcr.io/ocx-sh/ocx/sdkgen` lists
    the new canary tag and `ocx --remote index list ocx.sh/ocx/sdkgen` shows it.

### E2 `ocx-sh/index`: claim `ocx/sdkgen`

Grant: "merge the index claim". Branch `claim/ocx-sdkgen`, PR `claim: ocx/sdkgen`, one
added file `p/ocx/sdkgen.json`. Its keys are the eight required by
`../index/schema/root.schema.json` (`additionalProperties: false`): `name`
`ocx.sh/ocx/sdkgen`, `repository` `oci://ghcr.io/ocx-sh/ocx/sdkgen`, `owners`
`[{"login": "ocx-bot", "id": 309019509}]` (as `p/ocx/cli.json`), `status` `active`,
`deprecated_message` `null`, `created` `2026-12-15`, `desc` `null` (allowed until the bot
observes `__ocx.desc`), `tags` `{}`. Optional `superseded_by`, `upstream`, `source` and
`variants` are omitted, as for a first-party namespace. Verify: the required checks
`schema-validate`, `bot-test`, `bot-audit`, `workflows-lint`, `schema-validate-pr` green.
Merge before E1.14. Waiting: X1 (through E1.12's announce).

### E3 `../grimoire-lore`: promote the bundle (no grant — would-be issue)

Files from `lore/`: `rules/sdk-family.md`, `skills/sdk-family-reference/**`,
`bundles/sdk-family-essentials.toml`, `docs/sdk-family*.md`, a logo, the three
`publish.toml` entries of `lore/publish.toml`, one `artifacts` line in `taskfile.yml`.
Verify there: `ocx exec task -- task verify`. After publishing, this repo swaps the path
sources for the bundle. Written by FIN.4; no in-repo step waits.

### E4 `../conventions`: `fleet.toml` entry (no grant — would-be issue)

The `[repos.ocx-sdk-rust]` entry of `discover_conventions_render.md` §6. Verify there: the
repo's drift check lists the repo. Written by FIN.4; no in-repo step waits.

### E5 `../website`: claim `/integrations/rust/` (no grant — would-be issue)

`nav.json` claim and hub entry of `discover_docs_and_lore.md` A2, the test twins, a theme
release. Verify there: the theme test suite. After the release, this repo drops the SITE.1
patch. Written by FIN.4; no in-repo step waits.

### E6 `ocx-sh/ocx` website page (no grant — would-be issue)

`website/src/content/docs/integration/rust.mdx`, the sidebar line and the
`integration/index.md` lines, from `.agents/drafts/ocx-website-integration-rust.mdx`
(DOCS.5). This is not part of the E1 grant. Written by FIN.4; no in-repo step waits.

### E7 Owner acts

Bunny storage zone `sh-ocx-ocx-sdk-rust`, its edge rule and `BUNNY_STORAGE_KEY` in the
`ocx.sh` environment; the `run-deep` label and the `basic-gate` ruleset; merging this
repository's PR; the `ocx` 0.7.0 release. The first crates.io publish is a one-time token
publish by the owner, because crates.io registers a trusted publisher only for an existing
crate. The owner then registers this repository and `release.yml` as the trusted publisher;
the workflow keeps `id-token: write`, `rust-lang/crates-io-auth-action@v1` and the optional
environment. The first publish needs a `0.7.0` row in `dist.json` for `TESTED_OCX`.

### X1 Switch to the published sdkgen package (meta-orchestrator)

Preconditions: E1 merged, its canary run published `sdkgen` under `0.7.0-canary_<ts>`, E2
merged and announced. A follow-up commit on this branch binds `sdkgen` in
`[group.lint.tools]`, moves `ocx` to the same tag, runs `ocx lock`, records
`<image>:<tag>@<digest>` in `Cargo.toml` and deletes the vendored corpus in favour of
`$SDKGEN_CORPUS`. Verify: `task sdkgen:check` in OCI mode shows an empty diff
(byte-identical); `task test:integration` passes on the new tag. If the preconditions do
not hold when this PR is finalized, X1 stays a would-be issue (FIN.4).

### X2 Windows local run (owner machine, meta-orchestrator)

Run `OCX_WINTEST_DIR='C:\Users\<user>\ocx-sdk-rust-wintest' scripts/wintest.sh` from WSL
on the integrated tree: default profile plus the registry-free integration subset. A
failure becomes a fix pipeline; CI's Windows deep tier stays the gate.

## Traceability

| # | Goal criterion | Pipelines and steps | External acts | At finalize |
|---|---|---|---|---|
| 1 | Same stack as `ocx` | CW.1, CW.2, CW.4, CI.1, CI.4 | — | met when the steps pass |
| 2 | AI rules for SDK maintenance | LORE.1, LORE.2, FIN.1 | E3 | `not met` for "published from `../grimoire-lore`"; evidence instead: `check-artifacts.py` passes on `lore/` and FIN.1 installs it by path source |
| 3 | Native ser/de layer | CW.3, GEN.1, GATE.2 | E1.1, E1.2 | met when the steps pass |
| 4 | Bootstrap with `www-setup` parity or adoption | NET.1 to NET.4, BOOT.1 to BOOT.5, INTEG.5 | — | met when the steps pass |
| 5 | Language features build on the native layer | IDIOM.1 to IDIOM.3, CI.3 | E1.1, E1.5, E1.6 | met when the steps pass |
| 6 | Python SDK values as input, bootstrap completeness | IDIOM.3, BOOT.5 | — | met when the steps pass |
| 7 | Future-proof for more SDKs and contract change | LORE.2, GATE.3, GEN.2 | E1.1, E1.2 | met when the steps pass |
| 8 | Stable API | GEN.2, GATE.3, CI.1, CI.2 | E1.1 to E1.3, E1.8, E1.9 | met when the steps pass |
| 9 | Stable, mature, does not break often | CI.1, CI.4, INTEG.1 to INTEG.5 | E1.4, E1.13, X2 | met when the steps pass |
| 10 | Docs on the website template, in the OCX site | SITE.1 to SITE.3, DOCS.1 to DOCS.5 | E5, E6, E7 | `not met` for "reachable under `/integrations/rust`" and the `rust.mdx` link; evidence instead: `task docs:build` with that base, `docs:check`, and the DOCS.5 draft |
| 11 | Follows `../conventions` | CW.1, FIN.3 | E4 | `not met` for "`fleet.toml` lists it"; evidence instead: `task baseline:check` passes and `.copier-answers.yml` records `v0.3.7` |
| 12 | `ocx.toml` loads the 0.7.0 canary, several versions | CW.4, INTEG.1, INTEG.4 | — | met when the steps pass |
| 13 | Generator by OCI address | GATE.1 | E1.11, E1.12, E1.14, E2, X1 | `not met` unless X1 runs; evidence instead: GATE.1's OCI-mode and digest tests and the git-mode record |
| 14 | Installed lore bundles as design context | every step's rule ids, LORE.3 | — | met when the steps pass |

## Dependencies

### Code Dependencies

Versions are verified at CW.2 against crates.io and the index; none is fixed here.

| Package | Version | Purpose |
|---------|---------|---------|
| `serde`, `serde_json` | current | default build, generated types |
| `ureq` (rustls), `rustls` (aws-lc-rs, needs a C toolchain), platform verifier, `sha2` | current | feature `bootstrap` (ADR D6) |
| `flate2` (miniz_oxide), `tar` ≥ 0.4.45 | current, `cfg(not(windows))` | feature `bootstrap` |
| `zip` ≥ 9.0.5, resolving to 9.7.x on 1.88 | current, `cfg(windows)` | feature `bootstrap` |
| `toml`, `tempfile`, `rustls` server | current | dev only |
| `ocx.sh/nextest-rs/cargo-nextest`, `ocx.sh/embarkstudios/cargo-deny` | exact | test and lint tools |
| `cargo-semver-checks`, `cargo-shear` | pinned archives (CW.4) | lint tools |
| copier | 9.18.2 via `uvx` | render |
| Astro, Starlight, `@ocx-sh/theme` | current exact | docs site |
| axe-core, `@axe-core/playwright`, `playwright-core` | 4.14.1, 4.14.1, 1.63.0 (ux-quality pins) | accessibility gate |

### Service Dependencies

| Service | Status | Notes |
|---------|--------|-------|
| `ghcr.io/ocx-sh/ocx/cli` canaries | Available | three kept; newest picked at CW.4 |
| `ghcr.io/ocx-sh/ocx/sdkgen` canary | Needed | E1.14, for X1 |
| `index.ocx.sh` `ocx/sdkgen` | Needed | E2 plus E1.12 announce, for X1 |
| Bunny zone for `/integrations/rust/` | Needed | E7 |

## Rollback Plan

1. Every pipeline lands as one merge commit on `hex/sdk-family-contract`: revert it.
2. E1 and E2 merges revert only by a new PR in their repositories, which this plan's grant
   does not cover; that is an owner act.
3. Nothing is published, so no registry state needs restoring.

## Risks

| Risk | Mitigation |
|------|------------|
| E1 slips and GEN waits | Wave-1 pipelines need nothing from E1; GEN.1 starts at E1.8 local, not at the merge. |
| E1 changes after GEN.1 regenerated | FIN.2 re-runs `sdkgen:check` against the pushed tip; a difference returns `infeasible` and the orchestrator adds a re-plan pipeline owning `src/generated/**`. |
| The pinned canary is pruned (three kept) | CW.4 picks the newest; X1 moves to the E1 canary. |
| The canary binary's contract map differs from the E1 base, so C-039 rejects it | GEN.1 checks the handshake against the binding before regenerating; INTEG.5 fails loudly naming the mismatch. |
| Pedantic backlog in 20,000 generated lines | E1.7 fixes it upstream from CW.8's numbers; LINT-19 carves out any code above 500. |
| `--cascade` moves a stable tag | E1.13 blocks the merge until read. |
| `aws-lc-rs` fails to build on a deep-tier OS | ADR D6 fallback to `ring`, recorded as a deviation. |
| The theme patch drifts from the next theme release | The `shortcut:` comment names E5; the patch is deleted with the theme bump. |
| X1's preconditions are not met when the rest is done | The branch ships in git-source mode after FIN.2; FIN.4 writes X1 as a would-be issue. |

## Checklist

### Before Starting

- [ ] ADR accepted by the owner
- [ ] Feature branch `hex/sdk-family-contract` checked out, tree clean after the `chore(plan):` commit
- [ ] E1 worktree created and E1.1 started

### Before PR

- [ ] All tests passing, deep tier included
- [ ] No lint errors; ratchet at baseline
- [ ] Docs gate green

### Before Merge

- [ ] Code review approved
- [ ] The integration gate passes
- [ ] The release gate passes - `/hex-finalize`
- [ ] No merge conflicts

## Review

Reviewed 2026-12-15: spec reviewer, architect, researcher; one fix round applied;
cross-model plan review skipped: no adversary configured (hex.md absent).

- [Spec review](../reviews/review_plan_ocx_sdk_rust_spec.md)
- [Architect review](../reviews/review_plan_ocx_sdk_rust_architect.md)
- [Pitfall review](../reviews/review_plan_ocx_sdk_rust_pitfalls.md)

Deferred findings:

- Spec, shippable line: GEN does not own the record line in `Cargo.toml`. The locks and
  the ratchet baseline also land in FIN.2, so the honest line is "shippable after FIN.2".
- Pitfall 9, optional part: no `-Z minimal-versions` job, because it needs a nightly
  toolchain beside the pinned one.
- Pitfall 12, optional part: `CREATE_NO_WINDOW` for GUI callers is a generated-spawn
  concern; it is not in E1 and stays a candidate follow-up.
- Architect 5, optional part: the generator does not reserve the hand-module names; the
  disjointness test (C-038) guards them here.
- Architect 1, residual: the kept-parameter emit for a widened required argument is the R4
  follow-up `ic-sdkgen-kept-required`; until then a widening is a Rust-only minor release.
