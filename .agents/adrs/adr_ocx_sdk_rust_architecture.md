# ADR: Architecture of the `ocx-sdk` Rust crate

## Metadata

**Status:** Proposed
**Status note:** Written by the architect worker of the hex planning run; the owner accepts or rejects.
**Date:** 2026-12-15
**Deciders:** repository owner
**Tier:** high
**Conventions:** deviates
**Domain Tags:** api, integration, security, devops
**Related:** `[discussion](../discussions/sdk-family-contract.md)` · `[upstream ADR](../../../ocx/.claude/artifacts/adr_ocx_interface_contract.md)`
**Supersedes:** none
**Superseded By:** N/A

One-way door: medium (the first crates.io publish fixes the crate name and the shape of the generated API; everything later is a semver-checked two-way door)

## Context

This repository is work package X4, contract C-038, of `../ocx/.claude/artifacts/plan_ocx_interface_contract.md`.
It publishes the Rust SDK for the `ocx` CLI as one crate, `ocx-sdk`.
The ratified discussion `.agents/discussions/sdk-family-contract.md` fixes the frame: one crate, committed `ocx-sdkgen` output, a hand-written layer for bootstrap, session config and retry only, cargo only, blocking API, 0.x.
Principle N2 of `../ocx/.claude/artifacts/adr_ocx_interface_contract.md` allows Rust `serde` and `serde_json` at runtime; the `bootstrap` feature needs a further documented exception.

The generator emits 9 files, about 20,000 lines (`.agents/research/discover_generated_crate.md` §2–§5).
Today it is not additive-safe: 190 report structs and 77 argument structs have public fields and no `#[non_exhaustive]`.
A new optional output field or flag is additive in the contract and a semver-major break in Rust.
No crate is published and no consumer exists, so fixing the generator output now is cheap.

Facts from the discovery files that correct assumptions of the discussion (discovery wins):

1. The handshake never compares the binary version with `contract::MINIMUM_OCX`. `Error::Unsupported` fires only when the version document lacks `contract`; skew otherwise shows as `ContractMismatch`. `MINIMUM_OCX` (`"0.6.4"`) is "the oldest release that publishes the contract", not a compatibility floor.
2. Nesting the output needs no generator change, but narrowing the surface does: the public `Args::push(&self, &mut Argv)` names `wire::Argv`.
3. `ocx-mirror` retries `package push`, a mutating command, on exit 75. Clause 9 forbids that by default; this ADR resolves it with an explicit opt-in.
4. The upstream N2 exception table lists `tokio` (off by default) for Rust and no bootstrap row. Async is a non-goal here; the bootstrap row is missing.
5. The generated `env::PUBLIC` doc says a child never inherits a public variable, while `spawn::child_environment` passes the parent environment through unchanged. The code is right; the doc is a generator defect.
6. `ghcr.io/ocx-sh/ocx/sdkgen` has no `0.7.0` build and no index claim, so the first regeneration runs the generator from a pinned `../ocx` commit.

```mermaid
flowchart LR
  accTitle: ocx-sdk containers
  accDescr: The caller uses the crate; the hand layer drives only the generated module, which alone spawns ocx; bootstrap alone touches the network.
  App["Caller program [Rust, blocking]"] -->|"typed calls"| Hand["Hand layer [session, retry, bootstrap]"]
  App -->|"typed calls"| Gen["Generated module [ocx-sdkgen output]"]
  Hand -->|"public generated API only"| Gen
  Gen -->|"spawn, no shell, JSON on stdout"| Bin["ocx binary [CLI process]"]
  Hand -->|"https, feature bootstrap"| Dist["setup.ocx.sh or mirror [HTTPS]"]
  Pkg["sdkgen package [OCI, pinned digest]"] -->|"regenerate and diff in CI"| Gen
```

## Decision Drivers

- Stability: an additive `ocx` contract change must be a non-breaking crate release (family clause 11, owner: "does not break too often").
- Thinness: "It's just an SDK." Hand-written code holds cross-cutting behaviour only and uses the generated public API (clause 10).
- Default build depends on `serde` and `serde_json` only; `bootstrap` is an off-by-default feature (N2).
- The generator owns the wire and process layer; nothing in `src/generated/` is edited by hand (clause 2).
- Every family clause has a runnable check in this repository.
- The first consumer, `ocx-mirror` on tokio, must be servable later without an async API.

## Industry Context & Research

**Research artifact:** `.agents/research/discover_generated_crate.md`, `research_bootstrap_surface.md`, `research_python_sdk_inventory.md`, `research_sdk_family_prior_art.md`
**Key insight:** shell-out SDKs that last (terraform-exec with hc-install, Pulumi Automation API) keep "locate or install the binary" apart from "drive the binary", and gate on the version the binary reports, which is the two-surface split of clause 6.

## Considered Options

::::choice[How is the published crate composed?]{#decision}

:::option[Generated module plus a thin hand layer, generator made additive-safe]{#o1 value=o1 recommended=true effort=M door=one-way}
Recommended because the generator owns the whole wire surface and an upstream fix makes additive contract changes non-breaking for every future release.

- Effect: users call generated per-command methods, build arguments with a constructor plus setters, and add session, retry and bootstrap from small hand modules.
- Pro: one source of truth for types and commands; a regeneration diff is the whole review of a contract change.
- Con: needs one batch of generator changes in `../ocx` before the first publish.
- Cost: medium; about 1,500 hand-written lines plus the upstream batch.
- Touches: C-001 to C-025, C-038 to C-041

```pseudo {title="crate layout"}
src/lib.rs            # crate docs, mod generated, pub use generated::*
src/generated/        # ocx-sdkgen output, byte for byte
src/session.rs        # typed session config over env names
src/retry.rs          # policy, classification, run
src/bootstrap/        # feature bootstrap only
```
:::

:::option[Hand-written facade over the generated module]{#o2 value=o2 effort=L door=one-way}
A hand-written facade owns its own argument and report types and converts to and from the generated ones.

- Effect: users see hand-curated types; the generated module is private.
- Pro: the facade can stay stable even if the generator output is not additive-safe.
- Con: a second SDK inside the SDK; every new command or field needs hand code, which clause 10 forbids.
- Cost: large and recurring with every contract change.

```pseudo {title="crate layout"}
src/lib.rs            # facade types, conversions
src/generated/        # ocx-sdkgen output, private
src/session.rs        # typed session config
src/retry.rs          # policy, classification, run
src/bootstrap/        # feature bootstrap only
```
:::

:::option[Publish the generated output as it is today]{#o3 value=o3 effort=S door=one-way}
The generated module is published unchanged and the hand layer sits on top, with no upstream change.

- Effect: users build arguments with struct literals and read public fields.
- Pro: no work in `../ocx`; fastest first publish.
- Con: every new optional flag or output field is a semver-major release, so the crate breaks with almost every `ocx` minor.
- Cost: small now, a major release per contract change later.

```pseudo {title="crate layout"}
src/lib.rs            # crate docs, mod generated, pub use generated::*
src/generated/        # ocx-sdkgen output today, struct literals public
src/session.rs        # typed session config over env names
src/retry.rs          # policy, classification, run
src/bootstrap/        # feature bootstrap only
```
:::

::::

:::matrix[Crate composition, weighted]{#decision-matrix for=decision}
| Criterion | Weight | o1 | o2 | o3 |
|---|---|---|---|---|
| API stability under contract evolution | 0.35 | 5 | 4 | 1 |
| Owned code size | 0.25 | 5 | 1 | 5 |
| Upstream cost | 0.15 | 3 | 5 | 5 |
| Consumer ergonomics | 0.25 | 4 | 4 | 3 |
:::

## Decision Outcome

**Recommended Option:** o1

**Rationale:** o1 is the only option that meets the stability driver without owning a second SDK. o3 fails stability outright. o2 meets it by hand-writing what the generator already emits, against clause 10. The upstream batch is cheapest now, before any publish. The ten sub-decisions below fill in o1.

### Consequences

**Positive:**
- An additive contract change regenerates to a patch release; `cargo-semver-checks` proves it on every pull request.
- The hand layer stays small: session, retry and bootstrap, none of them per-command.
- The default build carries two runtime dependencies.

**Negative:**
- The first publish waits for a generator batch in `../ocx` and for the sdkgen canary publish.
- Argument structs lose struct-literal construction; callers use `new(required…)` plus setters.
- A required argument widened to optional changes a constructor signature until the kept-parameter follow-up lands (D2).
- Consumers cannot build report structs or struct-like `Error` variants in their own tests, because both are `#[non_exhaustive]`. The documented route is a report deserialized with `serde_json` and a fake `ocx` binary passed to `Ocx::new`.

**Risks:**
- The generator batch slips. Mitigation: R0 of the rollout builds bootstrap from a pinned `../ocx` commit; session and retry wait for the batch; only the publish waits for the release.
- Pedantic lint hits in 20,000 generated lines. Mitigation: counted in the ratchet baseline, fixed in the generator, never suppressed here (D1).
- A canary `ocx` tag fails the conventions exact-pin check. Mitigation: open question 2.

**Confirmation:** the validation list passes, including the synthetic additive regeneration that `cargo-semver-checks` reports as non-breaking.
Reversibility: one-way for the crate name and the constructor-and-setter argument shape once published; two-way for everything inside the hand layer, which stays behind private fields, `#[non_exhaustive]` enums and setters.

## Sub-choices

| Axis | Chosen | Alternatives | Why |
|---|---|---|---|
| Crate name | `ocx-sdk` | `ocx-sdk-rust`, `ocx` | Upstream X5 names it; the repo suffix is not part of the name |
| Bootstrap entry points | `bootstrap::discover` (adopt only) and `bootstrap::ensure` (adopt, else download) | one `ensure` with a download flag | Two names make "download only on an explicit call" visible at the call site |
| Default download version | `bootstrap::TESTED_OCX`, recorded per release | latest stable | Latest may carry a ledgered contract break that the handshake refuses |
| Version compare | core `X.Y.Z` only, pre-release and build ignored | full semver precedence | A `0.7.0` canary must satisfy a `0.7.0` floor; Python SDK precedent |
| CA bundle semantics | replaces the trust store for bootstrap downloads | merged as extra roots | `OCX_INSTALL_CA_BUNDLE` grammar of `../www-setup`; the trust root is TLS to the dist origin (D6) |
| CA hand-off | `Found::into_ocx` sets `OCX_EXTRA_CA_CERTS` when bootstrap used a bundle and the caller's environment lacks it | none | Installer parity; closes the Python SDK gap |
| Archive formats | `.tar.gz` (`tar`, `flate2`, non-Windows) and `.zip` (`zip`, Windows), as target-cfg optional dependencies | add `.tar.xz` now; all three crates everywhere | Release archives use these; xz is additive later; nothing unused is compiled |
| Cache root | per-OS lookup in 15 lines (`XDG_CACHE_HOME`, `~/Library/Caches`, `LOCALAPPDATA`) | `dirs` crate | One call site; N2 keeps the feature lean |
| Concurrency | temp directory plus atomic rename, no lock, the install rules of C-041 | `fs4` file lock | Lock-free; a lost race validates and reuses the winner's install |
| Backoff wait | `std::thread::park_timeout` in slices, cancel-aware | `std::thread::sleep` | LINT-09 bans `sleep`; slices let a cancel token end the wait |
| Jitter source | `RandomState::new().build_hasher().finish()`, no input hashed, reduced to a fraction by division | `rand` | No dependency; jitter needs spread, not cryptography; not documented as uniform |
| Proxy | `HTTPS_PROXY`, `ALL_PROXY`, `NO_PROXY` (each upper and lower case) from the `Options` snapshot (C-040) | ureq reading the process environment | Corporate users need a proxy; the snapshot keeps reads testable || Setter naming | `with_<field>` | bare `<field>` | Matches the generated `Ocx::with_*`; never collides with a later getter |
| Recorded generator | `[package.metadata.ocx-sdk]` in `Cargo.toml`, checked against `ocx.lock` | separate `sdkgen.toml` | Travels inside the published `.crate`; `ocx.lock` already holds the digest |
| Corpus source until upstream ships it | vendored copy in `tests/conformance/` with a provenance file | sparse checkout at test time | Hermetic; a check compares it with the pinned commit |

## Decision record

Each decision lists at least three options with weighted scores (1 to 5), the choice, and how to undo it.

### D1. Crate layout and the embedded generated code

| Criterion | Share | A: private module, glob re-export | B: `pub mod generated`, curated re-exports | C: two crates | D: `build.rs` generation |
|---|---|---|---|---|---|
| Generator owns the surface, no drift | 0.35 | 5 | 2 | 4 | 4 |
| Regenerate gate simplicity | 0.25 | 5 | 5 | 4 | 1 |
| Path stability for users | 0.25 | 4 | 3 | 3 | 4 |
| Publish and operations cost | 0.15 | 5 | 5 | 2 | 1 |
| **Weighted** | | **4.75** | 3.45 | 3.45 | 2.80 |

**Choice: A.** `src/lib.rs` declares `#[path = "generated/lib.rs"] mod generated;` and `pub use generated::*;`.
The generator's own `lib.rs` therefore decides the public surface; a hand-picked list would drift.
`#[path]` makes the file a mod-rs file, so its `pub mod commands;` resolves inside `src/generated/`, as `../ocx/crates/ocx_sdkgen/tests/conformance.rs` already proves.
Hand modules `session`, `retry` and `bootstrap` (feature) sit at the root.
An explicit root item shadows a glob item of the same name without any warning.
So a test asserts that the generated root names are disjoint from `{session, retry, bootstrap}` (C-038).
Hand types are not re-exported at the root for the same reason; callers write `ocx_sdk::session::Session`.

- **Gate.** `task sdkgen:check` runs the pinned generator into an empty temporary directory and runs `diff -r` against `src/generated/`. An extra or stale file fails it, which a plain overwrite would miss. The generator comes from one of three sources: a git commit (`git+https://github.com/ocx-sh/ocx@<sha>`), the OCI package (`<image>:<tag>@<digest>`), or a local checkout named by `SDKGEN_SOURCE` for development.
- **Record per release.** `[package.metadata.ocx-sdk]` in `Cargo.toml` holds `sdkgen = "<image>:<tag>@<digest>"`, `minimum-ocx` and `tested-ocx`. `task sdkgen:check` also asserts the digest equals the `ocx.lock` entry of the sdkgen binding.
- **Lints on generated code.** No attribute is added to generated files and no module-level suppression exists (LINT-17). House lints apply in full. Pedantic and restriction hits enter the LINT-16 ratchet baseline, split into `generated:<code>` and `<code>` keys so a generated decrease cannot hide a hand-written regression. The one existing item-level `#[allow(clippy::disallowed_methods, reason = …)]` on `spawn::parent_environment` is legitimate under LINT-08 (the lint does not fire here) and counts toward the LINT-17 ceiling.
- **Fixed upstream, not here.** Likely hits per the discovery file: `missing_errors_doc` on the 77 command methods and `Ocx::call*`, `must_use_candidate` on getters, `match_same_arms` in `ExitCode::category`, `doc_markdown` in schema descriptions, `string_slice` in `env::matches_name`, `struct_excessive_bools` on `GlobalOptions`. R1 measures the real list with `cargo clippy --message-format=json` and files each code as a generator fix (IC `ic-sdkgen-lint`).

Undo: switch to B by adding `pub mod generated` beside the glob; additive.

### D2. Additive-safe generated API (upstream `ocx_sdkgen`)

| Criterion | Share | A: public fields, `#[non_exhaustive]`, `Default` plus field assignment | B: private fields, `new(required…)` plus `with_*` per optional argument | C: private fields, `new()` = `Default`, `with_*` for every field, unset required refused at run time | D: typestate builder |
|---|---|---|---|---|---|
| Additive safety per the ledger | 0.40 | 3 | 5 | 2 | 3 |
| Call-site ergonomics | 0.25 | 2 | 4 | 4 | 3 |
| Required argument checked at compile time | 0.15 | 1 | 5 | 1 | 5 |
| Generator cost | 0.20 | 5 | 3 | 3 | 1 |
| **Weighted** | | 2.85 | **4.35** | 2.55 | 2.90 |

**Choice: B, with private fields.** Each required argument is a parameter of `new`, in contract order. Each optional argument gets one `with_<field>` setter.
A new optional argument upstream is a new setter: additive, and `cargo-semver-checks` agrees.
A new required argument upstream is a new `new` parameter: a compile error for callers and a semver major, which matches the ledgered break.
C was scored too high before: it turns that ledgered break into an added setter that compiles, passes `cargo-semver-checks` and fails at run time.
C also needs every required scalar stored as `Option<T>`, because the argv layer emits `--x=` for an unset required flag and never refuses it.
B has one known cost: a required argument widened to optional, which the ledger calls additive.
The generator emits from the current contract, so the parameter leaves `new` and the signature changes.
The fix is a kept parameter: the generator reads the baseline contract and keeps a widened argument in `new` until the next ledgered break.
That is follow-up `ic-sdkgen-kept-required` (R4).
Until it lands, a widening is released as `0.(x+1).0` and named in the changelog as a Rust-only exception to family clause 11.
No widening is expected before the first publish, because the `ocx` 0.7.0 interface is frozen.
No run-time "required argument unset" path exists. `Error::InvalidArgument` stays for values the argv layer refuses, such as an empty identifier.

Generated shape, `ocx package attest` (required `--predicate`, `--type`, `<identifier>`; optional `--platform`, `--tags`, `--identity-token-stdin`, `--no-tty`):

```rust
/// The arguments of `ocx package attest`.
#[derive(Clone, Debug, PartialEq)]
pub struct PackageAttestArgs {
    platform: Option<String>,
    predicate: PathBuf,
    predicate_type: String,
    identity_token_stdin: Option<Secret>,
    no_tty: bool,
    tags: Vec<String>,
    identifier: String,
    // every other flag, private
}

impl PackageAttestArgs {
    /// `--predicate <PATH>`, `--type <TYPE>` and `<IDENTIFIER>`, the required arguments in contract order.
    pub fn new(
        predicate: impl Into<PathBuf>,
        predicate_type: impl Into<String>,
        identifier: impl Into<String>,
    ) -> Self;
    /// `--platform <PLATFORM>`.
    #[must_use] pub fn with_platform(self, value: impl Into<String>) -> Self;
    /// `--tags`, repeatable; replaces earlier values.
    #[must_use] pub fn with_tags<I: IntoIterator<Item = T>, T: Into<String>>(self, values: I) -> Self;
    /// `--identity-token-stdin`; written to stdin, never to argv.
    #[must_use] pub fn with_identity_token_stdin(self, value: Secret) -> Self;
    /// `--no-tty`.
    #[must_use] pub fn with_no_tty(self, value: bool) -> Self;
    pub(crate) fn push(&self, argv: &mut Argv);
}
```

Caller, in an external crate:

```rust
let args = PackageAttestArgs::new("sbom.cdx.json", "cyclonedx", "ghcr.io/acme/tool:1.2.3")
    .with_platform("linux/amd64")
    .with_no_tty(true);
let raw = ocx.package_attest(&args)?;
```

Rules per field kind: switch `bool` takes `bool`; optional takes `impl Into<T>` and stores `Some`; multiple takes `IntoIterator` and replaces; secret takes `Secret`; a required argument is a `new` parameter taking `impl Into<T>` (`IntoIterator` when multiple). A struct with no required argument also derives `Default`, and its `new()` takes no parameter. `GlobalOptions` gets the same treatment.

Argument structs carry no `#[non_exhaustive]`: all their fields are private, so it would add nothing.
`#[non_exhaustive]` lands on: the 190 report structs (fields stay public, read-only in practice), `env::EnvVar`, `Limits`, `Raw`, `Handshake`, and the struct-like variants `Error::Exited`, `Error::ContractMismatch`, `Error::Unsupported`, `Error::InvalidArgument` and `Outcome::Failed`.
It is required there: `cargo-semver-checks` treats a new public field on a constructible struct as a major break.
`Error::Exited` also gains `command: &'static str`, the words of the command that failed, so retry classifies on the error (D5).

Leaves the public API (become `pub(crate)`): the `spawn` module; `wire::{Argv, Presence, Hyphen, Invocation, field, payload}`; every `*Args::push` and `GlobalOptions::push`; `Ocx::argv` and `Ocx::call`, `call_outcome`, `call_empty`, `call_raw`, `call_passthrough`; `runtime::{decode_report, check_version, locate}`. Stay public: `wire::{Secret, Unknowns}`, `contract::{decode_root, Decoded, …}`, `env`, `types`.

Proof: `tests/api.rs` is an integration test that links the crate by name. It builds `PackageAttestArgs` through `new` and setters and `GlobalOptions` through setters, matches `Error::Exited { status, .. }`, and reads a report field. `compile_fail` doctests on `src/lib.rs` show three things do not compile outside the crate: `use ocx_sdk::wire::Argv;`, a struct literal `PackagePullArgs { packages: vec![] }`, and `PackageAttestArgs::new()` without its required arguments. In-repo tests of `../ocx` cannot catch this: they include the golden as a module of the same crate.

Undo: making a field public again, or adding a getter, is additive; removing a setter or a `new` parameter is a break.

### D3. Session configuration

| Criterion | Share | A: none, callers use `Ocx::with_env` | B: Python-style typed struct, parsed values | C: hand-typed setters per variable, plus `var` | D: generator emits one typed setter per public variable | E: `var` and `secret` over generated name constants |
|---|---|---|---|---|---|---|
| Clause 6 fidelity, no re-parsing | 0.35 | 5 | 2 | 3 | 3 | 5 |
| Drift risk against `ocx` | 0.30 | 5 | 2 | 2 | 5 | 5 |
| Usability | 0.20 | 1 | 5 | 4 | 5 | 3 |
| Upstream cost | 0.15 | 5 | 5 | 5 | 2 | 4 |
| **Weighted** | | 4.20 | 3.05 | 3.20 | 3.85 | **4.45** |

**Choice: E,** in `src/session.rs`, over one generator addition (`ic-sdkgen-env-names`).
C and D were weighed against `../ocx/crates/ocx_sdkgen/tests/golden/rust/env.rs`.
The manifest carries each name, a value kind and a secret flag, so emission would be mechanical.
It does not state the value grammar: `bool` names no accepted spelling, and `choice` lists no choices.
A typed setter would therefore encode `ocx` grammar the manifest does not state. C does it by hand, D in the generator.
C also skips `OCX_AUTH_{REGISTRY}_TYPE` and makes each variable a public API to deprecate on a rename.

`Session` is an ordered list of environment pairs:

- `var(name: EnvName, value)` writes one pair; `secret(name: EnvName, value)` writes one pair whose value `Debug` always redacts.
- `EnvName` values come from generated constants in `env`, one per public variable (`env::OCX_OFFLINE`). A typo is a compile error.
- A name with a `{REGISTRY}` segment is a generated `EnvPattern` (`env::OCX_AUTH_REGISTRY_TOKEN`). Its `fill(segment)` inserts the caller's slug verbatim. The crate never computes the slug, because that is `ocx` logic (clause 1).
- Values pass through as `OsString`, never parsed. JSON settings (`OCX_PATCHES`, `OCX_MIRRORS`) take the caller's JSON text; booleans take the spelling `ocx` documents.
- Environment is the carrier, not `GlobalOptions`, because `ocx` forwards `OCX_*` to child `ocx` processes and flags do not reach them.

An `ocx` rename of a public variable removes its constant, so it surfaces as a compile error.
The rename is a ledgered contract break, so the regeneration is a breaking release, and `cargo-semver-checks` agrees.

Per-child secrets: `Ocx` is cheap to clone and the clone keeps the cached handshake. The mirror pattern is `ocx.clone().with_env("OCX_IDENTITY_TOKEN", token)` per child, or `session.clone().secret(env::OCX_IDENTITY_TOKEN, token).apply(ocx.clone())`. `Debug` redacts a value written by `secret` and every name where the public `env::is_secret` is true.

Undo: D becomes the path once the manifest states the value grammar of each kind; `var` and `secret` stay, so the change is additive.

### D4. Timeout and cancellation

| Criterion | Share | A: none, document a caller thread plus `CancelToken` | B: hand helper with a watcher thread | C: generated `Limits::timeout` checked in the spawn poll loop |
|---|---|---|---|---|
| Correct kill semantics and error | 0.35 | 2 | 3 | 5 |
| No extra threads or moving parts | 0.25 | 4 | 2 | 5 |
| API stability | 0.20 | 5 | 3 | 5 |
| Time to availability | 0.20 | 5 | 5 | 2 |
| **Weighted** | | 3.70 | 3.15 | **4.40** |

**Choice: C, in the first generator batch.** The spawn loop already polls every 5 ms for exit, cancel and output size; a deadline check there costs one comparison.
Upstream adds `Limits::timeout: Option<Duration>` (default `None`) and `Error::TimedOut`. Expiry follows the cancel path: interrupt, `cancel_grace`, kill.
`ic-sdkgen-timeout` rides in R1 and is a pre-publish gate, so no mature-labelled release ships without a deadline knob.
Kill reaches the whole process tree: the child starts in its own process group on Unix and the group is killed; on Windows a kill-on-close Job Object holds it.
`Child::kill` alone ends only the direct child, so a grandchild would survive and keep the stdout pipe open.
N2 forbids `libc` and `windows-sys`, so the generated spawn declares the few FFI functions itself; LINT-07 then needs a deviation (see `## Architectural deviations`).
A timeout is per call, so a retried call gets a fresh deadline per attempt, which matches the mirror.
B is rejected: one token per `Ocx` means the helper must replace the caller's token, and it can only return `Error::Cancelled`.
Deferred: a total deadline across retries, and any async adapter. A tokio caller uses `spawn_blocking` and fires the `CancelToken` on drop.

Undo: none needed; a hand helper can still be added later.

### D5. Retry

| Criterion | Share | A: `retry::run(&policy, closure)`, classifying on the error's command | B: `retry::run(&policy, command, closure)` with a caller string | C: generated runtime hook `Ocx::with_retry` | D: hand wrapper type mirroring every command |
|---|---|---|---|---|---|
| Clause 9 enforced by default | 0.35 | 5 | 3 | 5 | 5 |
| Stays in the settled layering | 0.25 | 4 | 5 | 2 | 1 |
| Call-site simplicity | 0.20 | 5 | 4 | 5 | 4 |
| Reusable from an async loop | 0.20 | 5 | 4 | 2 | 2 |
| **Weighted** | | **4.75** | 3.90 | 3.65 | 3.20 |

B fails closed silently: a typo in the string disables retry. Its string is also unrelated to the closure, so `"package pull", || ocx.package_push(..)` bypasses the mutating guard.
A needs two generator additions (`ErrorDocument.command` already exists), which costs one point on layering.

**Choice: A,** in `src/retry.rs`:

```rust
let paths = retry::run(&RetryPolicy::default(), || ocx.package_pull(&args))?;
let push = RetryPolicy::default().with_mutating(true);   // explicit opt-in
let report = retry::run(&push, || ocx.package_push(&push_args))?;
```

- Retryable: `Err(Error::Ocx(doc))` with `doc.error.retryable`, or `Err(Error::Exited { status: Some(75), .. })`. Nothing else, never a message match.
- The failing command comes from the error: `doc.command` for `Error::Ocx`, and the generated `command: &'static str` on `Error::Exited` (D2).
- A command in the generated `contract::PASSTHROUGH` is never retried, even with opt-in. A command outside `contract::COMMANDS`, or an empty one, is never retried (fail closed).
- A command in the generated `contract::MUTATING` is retried only with `with_mutating(true)`. Both lists come from `ic-sdkgen-command-traits` in R1; no hand list exists.
- Defaults, the family's shared values from the Python SDK: 3 attempts in total, 1 s initial delay, factor 2, 30 s cap, full jitter. The mirror's schedule (1 s, doubling, 30 s cap, jitter) is the default plus `with_mutating(true)`.
- An async caller uses `policy.should_retry(&err)` and `policy.delay(n)` in its own loop. `should_retry` is the exact decision `run` makes.

Undo: none needed; the closure-only signature is the one that ships.

### D6. Bootstrap (`bootstrap` feature)

API: C-015 to C-024 and C-039 to C-041. Cache: `<cache-root>/ocx-sdk/v1/<version>/<target>/` holding `ocx[.exe]` and `source.json` (`archive_sha256`, `binary_sha256`, `url`); `<cache-root>` is `Options::with_cache_dir` or the per-OS cache directory.

- **Adoption is compatibility, not presence.** A candidate binary is accepted only when its handshake's contract map matches the generated `contract::{ERRORS, COMMANDS, REPORTS}` (C-039). A `PATH` or cache `ocx` that would refuse every command is skipped, so `ensure` still downloads the binary that works.
- **Install.** Download and extract into `<cache-root>/ocx-sdk/v1/.tmp-<random>/`, fsync and close the file, smoke-test, then rename into place. The rules for `ETXTBSY`, a lost race, Windows access-denied errors, a mismatched entry and `force` are C-041.
- **Archives.** `.tar.gz` on Linux and macOS, `.zip` on Windows. Only the single `ocx[.exe]` member is read, never a general unpack: `tar` entries are iterated and matched by exact path and `is_file()`, never `unpack`; `zip` uses `ZipArchive` and its central directory, never `extract()` or `ZipStreamReader`. The entry reader is wrapped in `Read::take` at 512 MiB, and declared sizes are ignored.
- **Trust.** The trust root is TLS to the dist origin. The sha256 comes from `dist.json`, fetched under the same trust store. It guards against a tampered mirror or archive host, not against a compromised dist origin or CA. The hardened path is a digest-pinned dist URL (`dist/<sha256>.json`) whose digest the caller got out of band. A signature check is the named family follow-up `fu-binary-signature`.
- **Proxy.** C-040. `ureq` is built with an explicit proxy from the `Options` snapshot, never from the process environment, with `https_only(true)` and `max_redirects(5)` set explicitly.
- **Program paths.** Bootstrap passes absolute paths to `Ocx::new`. A pin ending in `.bat` or `.cmd` is rejected, because Windows runs it through `cmd.exe`.

HTTP and TLS stack:

| Criterion | Share | `ureq` (rustls) | `reqwest` blocking | `minreq` | `curl` subprocess |
|---|---|---|---|---|---|
| Maintenance | 0.25 | 4 | 5 | 2 | 4 |
| Dependency weight | 0.25 | 4 | 2 | 5 | 5 |
| Fit for a blocking library | 0.20 | 5 | 2 | 5 | 3 |
| TLS control (rustls, one provider, platform verifier, CA replace) | 0.15 | 5 | 4 | 3 | 2 |
| Platform reach (Linux, macOS, Windows) | 0.15 | 4 | 5 | 4 | 3 |
| **Weighted** | | **4.35** | 3.50 | 3.80 | 3.60 |

`reqwest` is the crate of record, but its blocking client runs a tokio runtime on a hidden thread, which a blocking library should not carry. `minreq` maintenance is unverified. `curl` makes the SDK depend on a host tool and its exit codes.

Chosen set: `ureq` with rustls and one explicit crypto provider (`aws-lc-rs` per the crates-of-record row; fall back to `ring` only if a deep-tier OS cannot build it, recorded as a deviation), the platform verifier for default roots, `sha2`, `flate2` on `miniz_oxide`, `tar` at 0.4.45 or later, `zip` at 9.0.5 or later with `deflate` only and an explicit entry loop.
The `zip` requirement stays loose enough for 9.7.x to resolve, because 9.8 and later declare MSRV 1.89.
`zip` is a Windows-only optional dependency and `tar` plus `flate2` are non-Windows optional dependencies, all enabled by `bootstrap`.
`aws-lc-rs` needs a C toolchain, and cmake or NASM on some Windows setups; the `bootstrap` feature docs say so, and the Windows deep tier runs on a stock runner.
SOCKS proxies need ureq's `socks-proxy` feature, which is not enabled; a `socks` proxy value returns `Error::Proxy`. Hashing alternatives weighed: `aws-lc-rs` digest (couples hashing to the TLS provider) and `ring` digest (same coupling); `sha2` is pure Rust and the house choice. Archive alternatives weighed: system `tar` (host-tool dependence) and an xz decoder (no release archive needs it). No version numbers here: the builder verifies current versions, feature names, MSRV and liveness against the crates.io API (DEP-01, DEP-02) at implementation time. No third-party type appears in a public signature.

Undo: the stack is private to the feature; swapping it changes no public API.

### D7. Error model of the hand layer

| Criterion | Share | A: one umbrella enum | B: per-module types, retry returns the generated `Error` | C: generator adds `Error::Other(Box<dyn Error>)` | D: `thiserror` enums |
|---|---|---|---|---|---|
| Call-site transparency | 0.30 | 2 | 5 | 4 | 5 |
| Extensibility | 0.30 | 4 | 4 | 3 | 4 |
| No new default dependency | 0.20 | 5 | 5 | 5 | 1 |
| `source()` chains | 0.20 | 5 | 5 | 3 | 5 |
| **Weighted** | | 3.80 | **4.70** | 3.70 | 3.90 |

**Choice: B.** `retry::run` returns the generated `Error` of the last attempt, so wrapping a call in retry changes no types. `Session` is infallible. `bootstrap::Error` is its own `#[non_exhaustive]` enum with a hand-written `Display` and `std::error::Error::source()`; it wraps the generated `Error` from the handshake. No `thiserror`: N2 keeps the default build free of it, and two impls are small.

Undo: an umbrella enum can be added later with `From` impls; additive.

### D8. Stability policy

| Criterion | Share | A: `cargo-semver-checks` plus MSRV floor job plus one-minor deprecation | B: `cargo-semver-checks`, MSRV equals the pinned toolchain (house TOOL-02) | C: public-API snapshot diff | D: review only |
|---|---|---|---|---|---|
| Catches breaks before release | 0.40 | 5 | 5 | 4 | 1 |
| Consumer reach | 0.30 | 5 | 2 | 3 | 3 |
| Maintenance cost | 0.30 | 3 | 5 | 3 | 4 |
| **Weighted** | | **4.40** | 4.10 | 3.40 | 2.50 |

**Choice: A.**
- `cargo semver-checks check-release --all-features` on every pull request. Baseline: the last published release; before the first release, `--baseline-rev` of the first merge commit on `main`. On the pull request that adds the crate, `main` has no `Cargo.toml`, so the check skips with a printed reason.
- The tool does not catch every break: it cannot see run-time behaviour, and some type and feature-set changes escape it. Required-ness is guarded by the ledger and a contract-level test (the additive proof and its negative control, S-007), not by the tool alone.
- MSRV: the generated code uses edition-2024 let-chains (`runtime.rs`, `call_passthrough`). Let-chains stabilised in Rust 1.88.0, edition 2024 only (verified in the Rust 1.88.0 release post, 2025-06-26). The floor is therefore 1.88. The declared `rust-version` is the higher of 1.88 and the MSRV of the `--all-features` dependency set, verified by the builder. Raising it is a minor release named in the changelog. The toolchain pin follows `../ocx/rust-toolchain.toml` (1.95.0 today).
- MSRV checks: edition 2024 defaults to the MSRV-aware resolver, so the committed lock is MSRV-aware. CI builds the declared MSRV with `--all-features --locked`. A second job resolves without the lock under the MSRV toolchain with `CARGO_RESOLVER_INCOMPATIBLE_RUST_VERSIONS=fallback`, as a consumer would (plan contract C-042).
- The generator can raise the MSRV silently by emitting newer syntax. `ocx_sdkgen` CI therefore compiles the golden at the SDK's declared floor (E1 job, `ic-sdkgen-msrv`).
- Deprecation: an API is `#[deprecated]` for at least one minor release before removal.
- Upstream breaks: an additive contract change regenerates to `0.x.(y+1)`. A ledgered break regenerates to `0.(x+1).0`, and to a major after 1.0. `cargo-semver-checks` must agree with the ledger; a disagreement fails the release. The one known exception is a widened required argument until `ic-sdkgen-kept-required` lands (D2).
- Each release records the sdkgen digest, `minimum-ocx` and `tested-ocx` in `[package.metadata.ocx-sdk]` and in its changelog entry.

Undo: tightening or loosening the MSRV is a minor release.

### D9. Test architecture

Binary resolution for the integration suite:

| Criterion | Share | A: task resolves each binding, passes `OCX_SDK_TEST_BINARY` at run time | B: `option_env!` at compile time | C: `ocx exec -g test`, binary from `PATH` | D: tests bootstrap the binary |
|---|---|---|---|---|---|
| Several bindings (`ocx`, `ocx-previous`) | 0.35 | 5 | 4 | 1 | 3 |
| No network at test time | 0.25 | 4 | 4 | 4 | 1 |
| Loud failure when missing | 0.20 | 5 | 5 | 3 | 4 |
| Plain cargo friendliness | 0.20 | 4 | 2 | 5 | 4 |
| **Weighted** | | **4.55** | 3.80 | 2.95 | 2.90 |

**Choice: A.** C fails because both bindings install a binary named `ocx`. D fails because canaries are not in `dist.json`.

| Tier | What | Where it runs |
|---|---|---|
| (a) unit | `cargo nextest run` over `session`, `retry`, `bootstrap` internals, version compare, target map | every PR, Linux |
| (b) regenerate gate | `task sdkgen:check` (D1) | every PR, lint job |
| (c) conformance | `src/conformance_tests.rs`, `#[cfg(test)]`, in-crate because `spawn::child_environment` and `Raw` construction become crate-private. Corpus root: `$SDKGEN_CORPUS`, else the vendored `tests/conformance/`. Case floors 35 decode and 8 spawn, as upstream | every PR; deep tier on 3 OS |
| (d) integration | `tests/integration.rs`. `task test:integration` reads the `ocx.sh/ocx/cli` bindings of `[group.test.tools]` in `ocx.toml`, resolves each content path with `ocx --format json package which <id>` (exact flags verified by the builder), and runs `cargo nextest run --profile integration` once per binding with `OCX_SDK_TEST_BINARY` and `OCX_SDK_TEST_EXPECT=accept` or `refuse`. A missing variable panics; the default nextest profile excludes this binary by name. Registry: a local `registry:2` container on `localhost:5000` through `OCX_INSECURE_REGISTRIES` | every PR, Linux; registry-free subset on macOS and Windows |
| (e) bootstrap | `tests/bootstrap.rs` and `tests/bootstrap_net.rs`, feature `bootstrap`. A std `TcpListener` plus rustls server serves a fixture `dist.json` and archives. A test CA and leaf certificate, generated per test process, are trusted through `Options::with_ca_bundle`. Archives are built at test time around the binding's real binary, so the smoke test runs on every OS. The concurrent install test runs several threads at once, Windows included. No network | every PR, Linux; deep tier on 3 OS |
| (f) doc examples | Amended 2026-12-23: one file per example, `examples/<slug>.rs`, whose first line is `// doc: <slug>`. A `rust-run` fence in `docs/**/*.md` is that whole file, and the `text` fence after `<!-- output: <slug> -->` is what it prints. `tests/docs.rs` runs each program in an empty directory and compares both; negative tests cover a fence without a key, a changed file, a missing page and a missing output. The programs ship in the crate, so docs.rs shows them on the methods they call. The README fence is the quickstart without the key line, as `rust,no_run`, so `cargo test --doc` compiles it. A wrapper `scripts/doc_examples_rs.py` adds the `.rs` row to the docs-quality `RUNNERS` table, because `grim install` overwrites an edit to the installed script | every PR |
| (g) deep tier | `verify-deep.yml` on Ubuntu, macOS and a stock Windows runner: (a), (c), (e), the registry-free part of (d), and the synthetic additive regeneration (validation item 9) | nightly and on the `run-deep` label |

Undo: per tier; none is a public API.

### D10. Family rule mapping

| Criterion | Share | A: table here plus the Rust section of the bundle's `languages.md`, each row naming a test or task | B: machine-readable map checked by a script | C: bundle only |
|---|---|---|---|---|
| Drift between rule and checks | 0.40 | 3 | 5 | 2 |
| Cost | 0.30 | 5 | 2 | 5 |
| Reviewability | 0.30 | 4 | 3 | 3 |
| **Weighted** | | **3.90** | 3.50 | 3.20 |

**Choice: A,** plus the clause-7 parity file the family rule demands.

| # | Clause | Mechanism in this crate | Runnable check |
|---|---|---|---|
| 1 | Wrapper only | Hand code calls `Ocx` methods only; bootstrap runs only `ocx --format json version` | `grep -rn 'Command::new' src --exclude-dir=generated` is empty |
| 2 | Generated layer | `src/generated/` byte for byte | `task sdkgen:check` |
| 3 | Decode by the corpus | In-crate harness over the corpus | `cargo nextest run -E 'test(conformance::decode)'` |
| 4 | Spawn by the table | In-crate harness over `spawn/cases.json`; secret on stdin in (d) | `cargo nextest run -E 'test(conformance::spawn)'` |
| 5 | Refuse on skew | Generated handshake; `ocx-previous` binding expects refusal | `task test:integration` with `OCX_SDK_TEST_EXPECT=refuse` |
| 6 | Two surfaces | `session` writes only generated manifest names; `bootstrap` reads only `OCX_BINARY_PIN`, `PATH`, `OCX_INSTALL_*` and the proxy variables of C-040 | `session_names_are_public_env_vars`, `bootstrap_reads_only_its_variables` |
| 7 | Provision | C-015 to C-024 | `cargo nextest run --features bootstrap -E 'binary(bootstrap)'`; `tests/fixtures/www-setup-knobs.toml` parity test |
| 8 | Errors by code and slug | `Error::Ocx` carries exit code and detail; hand code never reads `message` | corpus error cases; `grep -rn '\.message' src --exclude-dir=generated` is empty |
| 9 | Retry | C-010 to C-014, classified on the error's command against the generated `contract::{MUTATING, PASSTHROUGH}` | `retry_*` unit tests; language-neutral cases once IC `ic-corpus-cases` ships |
| 10 | Thin idiom layer | Default build has two direct dependencies | `cargo tree -e normal --no-default-features --depth 1` equals `serde`, `serde_json` |
| 11 | Stable API | D2 shape (required arguments in `new`), D8 policy | `cargo semver-checks check-release --all-features`; validation item 9 and its negative control |

Undo: B can replace A later without touching code.

## Architectural deviations

House rules assume shipped binaries; a published library deviates here. These become a repo-local rule.

| Rule | Deviation | Reason |
|---|---|---|
| TOOL-02 | `rust-version` is a floor below the pinned channel, with an MSRV CI job. | A library is consumed as source. |
| REL-01 to REL-04 | No `[profile.dist]`, musl, glibc floor, SBOM or binary attestation. | No artifact is shipped. The `.crate` is source. Provenance comes from trusted publishing. |
| REL-05 | `cargo package --locked` and `cargo publish --dry-run` on PRs replace a dist plan. | No dist tool. |
| CI-10 | No release targets. Tests run natively on 3 OS in the deep tier. | Library. |
| LINT-16 | Baseline keys split into `generated:<code>` and `<code>`. | Generated counts must not mask hand regressions. |
| ERR-01 (rust-quality) | Hand-written `Display` and `Error` impls replace `thiserror`. | The upstream interface contract allows only `serde` and `serde_json` in the default build (principle N2, architecture record). |
| ASYNC-04 / non-negotiable 5 | `Limits::timeout` defaults to `None`. An `ocx` call has a deadline only when the caller sets one. | A long pull has no safe universal bound (ADR D4). |
| LINT-07 | `unsafe_code = "deny"`, not `forbid`. Only generated FFI items for the process-tree kill carry an item-level `allow` and a `// SAFETY:` comment. | N2 forbids `libc` and `windows-sys` (ADR D4). |
| HTTP client, crates-of-record table (no rule row; decision recorded in the architecture record) | `ureq` replaces `reqwest`. | Blocking fit and N2. |
| ASYNC-10 and the Retry row of the crates-of-record table | A hand-written jittered retry replaces `backon`. | N2. |
| Base directories, crates-of-record table (no rule row; decision recorded in the architecture record) | A per-OS cache lookup in the crate replaces `dirs`. | N2 and one call site. |
| Root certificates, crates-of-record table (no rule row; decision recorded in the architecture record) | `OCX_INSTALL_CA_BUNDLE` replaces the trust store. | `../www-setup` grammar. The trust root is TLS to the dist origin (ADR D6). |
| Dependency exceptions (no rule row; decision recorded in the architecture record) | Feature `bootstrap` adds runtime dependencies. They stay off in the default build. | Needs the exception row `ic-adr-n2-bootstrap` in the upstream N2 table. |

REL-06 (trusted publishing) is kept. The simpler alternative, copying the binary-oriented rule unchanged, was rejected: it would demand a ship profile and forbid the MSRV floor consumers rely on.

## Interface changes

Upstream changes this design needs, in `../ocx` unless named. Each block names its option.

::::interface-change[sdkgen Rust output, required-argument constructors, setters and non-exhaustive outputs]{#ic-sdkgen-additive surface=sdkgen-rust kind=changed compat=breaking option=o1}
Breaking for the golden only; no published consumer exists. Emitted from `src/rust.rs` (`struct_type`, `options_struct`, the `EnvVar` emit) and `templates/rust/runtime.rs`. Argument structs get private fields, `new(required…)` and one `with_<field>` per optional argument, and no `#[non_exhaustive]`. Outputs get `#[non_exhaustive]` per D2. The emitter stays rustfmt-stable (`LINE_WIDTH` 120).

:::example[Argument struct before]{#ex-args-before mode=pseudo shape=code side=before}
```rust
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PackagePullArgs { pub platform: Option<String>, pub packages: Vec<String>, … }
let a = PackagePullArgs { packages: vec!["x".into()], ..Default::default() };
```
:::

:::example[Argument struct after]{#ex-args-after mode=pseudo shape=code side=after}
```rust
#[derive(Clone, Debug, PartialEq)]
pub struct PackagePullArgs { platform: Option<String>, packages: Vec<String>, … }
let a = PackagePullArgs::new(["x"]).with_platform("linux/amd64");
```
:::
::::

::::interface-change[sdkgen Rust output, narrower public surface]{#ic-sdkgen-surface surface=sdkgen-rust kind=removed compat=breaking option=o1}
`spawn`, `wire::{Argv, Presence, Hyphen, Invocation, field, payload}`, every `push`, `Ocx::argv`, `Ocx::call*` and `runtime::{decode_report, check_version, locate}` become `pub(crate)`. The item-level `#[allow]` on `parent_environment` survives. `../ocx` tests that call `spawn::child_environment` still compile, because they include the golden as a module.

:::example[Generated lib.rs after]{#ex-lib-after mode=pseudo shape=code side=after}
```rust
pub mod commands; pub mod contract; pub mod env; pub mod runtime; pub mod types;
pub(crate) mod spawn; pub(crate) mod wire;
pub use commands::*;
pub use runtime::{CancelToken, Error, Handshake, Limits, Ocx, Outcome, Raw};
pub use wire::{Secret, Unknowns};
```
:::
::::

::::interface-change[sdkgen Rust output, command traits]{#ic-sdkgen-command-traits surface=sdkgen-rust kind=added compat=compatible option=o1}
Both lists ship in R1. `PASSTHROUGH` comes from the IR's command mode. `MUTATING` comes from a generator-owned table, checked against the `cli.json` command paths and seeded from the Python SDK list. A per-command `cli.json` marker replaces the table later (R4). `Error::Exited` gains the failing command's words.

:::example[contract.rs and runtime.rs additions]{#ex-traits mode=pseudo shape=code side=only}
```rust
/// Commands that run another program, which then owns stdout and the exit.
pub const PASSTHROUGH: &[&str] = &["exec", "launcher exec", …];
/// Commands that change state outside the local cache.
pub const MUTATING: &[&str] = &["package push", …];
// runtime.rs
Exited { status: Option<i32>, stderr: String, command: &'static str },
```
:::
::::

::::interface-change[sdkgen Rust output, environment name constants]{#ic-sdkgen-env-names surface=sdkgen-rust kind=added compat=compatible option=o1}
One constant per public variable, so `Session` names are checked at compile time (D3). A name with a `{…}` segment becomes a pattern whose `fill` inserts the caller's text verbatim.

:::example[env.rs addition]{#ex-env-names mode=pseudo shape=code side=only}
```rust
pub const OCX_OFFLINE: EnvName = EnvName::from_static("OCX_OFFLINE");
pub const OCX_AUTH_REGISTRY_TOKEN: EnvPattern = EnvPattern::from_static("OCX_AUTH_{REGISTRY}_TOKEN");
let name: EnvName = env::OCX_AUTH_REGISTRY_TOKEN.fill("GHCR_IO");
```
:::
::::

::::interface-change[sdkgen Rust output, per-call timeout and process-tree kill]{#ic-sdkgen-timeout surface=sdkgen-rust kind=added compat=compatible option=o1}
Rides in R1 and gates the first publish (D4). Expiry and cancel kill the process group on Unix and the Job Object on Windows.

:::example[Timeout use]{#ex-timeout mode=pseudo shape=code side=only}
```rust
let mut limits = Limits::default();
limits.timeout = Some(Duration::from_secs(3600));
let ocx = ocx.with_limits(limits);       // expiry: interrupt, cancel_grace, kill the process tree
// Err(Error::TimedOut) on expiry
```
:::
::::

::::interface-change[sdkgen CI, golden compiled at the SDK floor]{#ic-sdkgen-msrv surface=sdkgen-ci kind=added compat=compatible option=o1}
One `ocx_sdkgen` CI job compiles the Rust golden with the SDK's declared `rust-version` toolchain (1.88 today), so the emitter cannot raise the floor silently (D8).

:::example[CI job]{#ex-msrv mode=pseudo shape=config side=only}
```pseudo
job sdkgen-golden-msrv: toolchain 1.88, cargo check on the external-crate test crate of E1
```
:::
::::

::::interface-change[sdkgen Rust output, lint-clean emit and env doc fix]{#ic-sdkgen-lint surface=sdkgen-rust kind=changed compat=compatible option=o1}
Per code from the R1 clippy measurement: `# Errors` sections, `#[must_use]`, merged match arms, backticked identifiers. The `env::PUBLIC` doc is corrected to say children inherit the parent environment.

:::example[Command doc after]{#ex-lint mode=pseudo shape=code side=after}
```rust
/// Runs `ocx package pull`.
///
/// # Errors
///
/// [`Error::Ocx`] when ocx fails with an error document, and the errors of running it.
```
:::
::::

::::interface-change[sdkgen package, canary publish and corpus]{#ic-sdkgen-package surface=sdkgen-package kind=added compat=compatible option=o1}
`release.yml` `post-sdkgen` also runs on the canary track, under the same `0.7.0-canary_<timestamp>` tag; `.claude/tests/test_workflows.py` guards and `workflow-release.md` change with it; `prune.yml` keeps three sdkgen canaries. `sdkgen:package` copies `crates/ocx_schema/contract/conformance` to `content/share/conformance`, so one digest pins generator, contract and corpus.

:::example[Package metadata env entry]{#ex-package mode=pseudo shape=config side=after}
```json
{ "env": [
  { "key": "PATH", "value": "${installPath}/bin" },
  { "key": "SDKGEN_CORPUS", "value": "${installPath}/share/conformance", "type": "constant" }
] }
```
:::
::::

::::interface-change[Conformance corpus, handshake and retry cases]{#ic-corpus-cases surface=conformance-corpus kind=added compat=compatible option=o1}
Language-neutral cases so clauses 5 and 9 gain a shared check (settled in the discussion).

:::example[Retry case]{#ex-retry-case mode=pseudo shape=config side=only}
```json
{ "command": "package push", "exit_code": 75, "document": true,
  "retry": { "default": false, "opt_in_mutating": true } }
```
:::
::::

::::interface-change[Upstream ADR, N2 exception row]{#ic-adr-n2-bootstrap surface=adr-interface-contract kind=added compat=compatible option=o1}
`../ocx/.claude/artifacts/adr_ocx_interface_contract.md` § Zero-dependency exceptions gains one row; this ADR cites it and does not re-decide N2.

:::example[Exception row]{#ex-adr-exception mode=pseudo shape=config side=only}
```pseudo
| Rust | ureq, rustls with one provider, sha2, flate2, tar, zip (feature bootstrap, off by default) | std has no HTTP, TLS, SHA-256 or archive support |
```
:::
::::

::::interface-change[ocx-sdk crate, new public API]{#ic-crate-api surface=ocx-sdk kind=added compat=compatible option=o1}
The hand-written surface of this repository, specified in C-006 to C-025 and C-038 to C-041.

:::example[First use]{#ex-first-use mode=pseudo shape=code side=only}
```rust
let ocx = Session::new().var(env::OCX_OFFLINE, "1").apply(Ocx::discover()?);
let paths = retry::run(&RetryPolicy::default(), || ocx.package_pull(&args))?;
```
:::
::::

:::not-verified{#nv-1}
- No interface change above has run; every example is a sketch.
- The clippy hit list behind `ic-sdkgen-lint` is qualitative until R1 measures it.
- Whether `ocx package push --cascade` on a canary tag writes only the rolling canary tag is unread upstream.
- Crate versions, features and MSRV of the bootstrap set are unverified until the builder checks crates.io.
- The exact `ocx package which` invocation for binding resolution is unverified.
- That `ErrorDocument.command` spells commands as `contract::COMMANDS` does is read from the golden doc comment only; C-014's membership test proves it.
- ureq 3's own proxy and `NO_PROXY` defaults are unread; C-040 sets both explicitly so the defaults do not matter.
- Whether the `ocx_sdkgen` compat checker already loads a baseline contract, which `ic-sdkgen-kept-required` needs, is unread.
:::

## Non-Functional Requirements

| Axis | Impact of this decision |
|---|---|
| Scalability | not affected; one process per call, as generated |
| Availability | Retry covers exit 75 only; bootstrap retries transport errors three times (1 s, 2 s) like the installers |
| Latency | One `ocx version` per `Ocx` instance, reused by clones; retry adds at most 30 s per wait by default |
| Security | Trust root is TLS to the dist origin; sha256 from the manifest guards mirrors and archive hosts; a digest-pinned snapshot is the hardened path; https only, redirects included; size caps (manifest 1 MiB, archive 256 MiB, decompressed entry 512 MiB); single-member extraction; adoption only on a matching contract map; cache root refused when a symlink or group- or world-writable; secrets redacted in `Debug`; no signature check (family follow-up `fu-binary-signature`) |
| Cost | not affected |
| Operability | No machine change: no PATH, profile or `ocx self setup`; one cache directory; every error carries a source chain |

## Contracts

### 1. Crate surface

**C-001 Root surface.** The crate root exposes the generated surface by `pub use generated::*` and the modules `session`, `retry`, and `bootstrap` under feature `bootstrap`. After `ic-sdkgen-surface`, `ocx_sdk::wire::Argv`, `ocx_sdk::spawn`, `*Args::push` and `Ocx::call*` do not resolve from another crate. Check: `compile_fail` doctests in `src/lib.rs`; `tests/api.rs` compiles.

**C-002 Default dependencies.** `cargo tree -e normal --no-default-features --depth 1` lists exactly `serde` and `serde_json`. Enabling `bootstrap` adds only the D6 set. No third-party type appears in any public signature, `bootstrap` included.

**C-003 Generated code unchanged.** `task sdkgen:check` regenerates with the binary named in `[package.metadata.ocx-sdk] sdkgen` into an empty directory. `diff -r` against `src/generated/` is empty, and the recorded digest equals the `ocx.lock` entry. Any extra, missing or changed file fails.

**C-004 Argument construction.** For every `*Args` and `GlobalOptions`: fields are private; `new` takes one parameter per required argument, in contract order, per the D2 kinds; one `with_<field>` exists per optional argument; no `#[non_exhaustive]`. A type with no required argument also implements `Default`, and its `new()` equals `default()`. Omitting a required argument is a compile error; no run-time "required argument unset" path exists. A repeated setter replaces the earlier value.

**C-005 Non-exhaustive outputs.** Report structs, `EnvVar`, `Limits`, `Raw` and `Handshake` are `#[non_exhaustive]` with public fields. The struct-like variants of `Error` and `Outcome::Failed` are `#[non_exhaustive]`. `Error::Exited` carries `command: &'static str`, the words of the failing command. An external crate reads every field and matches with `..`.

**C-038 Root names disjoint.** No item reachable at the generated root (`src/generated/lib.rs` and its glob re-exports) is named `session`, `retry` or `bootstrap`. A test fails naming the clashing item.

### 2. Session

**C-006 Session.** Sketch:
```rust
#[derive(Clone, Default)] pub struct Session { /* ordered (OsString, OsString, redact: bool) */ }
impl Session {
  pub fn new() -> Self;
  pub fn var(self, name: EnvName, value: impl Into<OsString>) -> Self;
  pub fn secret(self, name: EnvName, value: impl Into<OsString>) -> Self;
  pub fn apply(&self, ocx: Ocx) -> Ocx;
}
```
`EnvName` comes only from the generated `env` constants or `EnvPattern::fill`. Values pass unchanged as `OsString`. `Session` has no per-variable setter.

**C-007 Apply order.** `apply` takes the `Ocx` by value and calls `with_env` once per pair, in insertion order. A later pair for the same name wins. A `with_env` called after `apply` overrides the session. `var(env::OCX_OFFLINE, "0")` overrides an inherited `OCX_OFFLINE=1`.

**C-008 Redaction.** `Debug` of `Session` prints `<redacted>` for every value written by `secret` and for every name where `env::is_secret` is true, including a filled `OCX_AUTH_{REGISTRY}_TOKEN`. It never prints a secret value. `Session` has no `Display`.

**C-009 Per-child variation.** A clone of an `Ocx` whose handshake has run does not run `ocx version` again. Edge: a clone made before the first call runs its own handshake once.

### 3. Retry

**C-010 Policy.** `RetryPolicy::default()`: 3 attempts in total, 1 s initial delay, factor 2, 30 s cap, full jitter, mutating off, no cancel token, real waiting. Setters: `with_attempts(u32)` (0 is treated as 1), `with_initial_delay`, `with_max_delay`, `with_jitter(bool)`, `with_mutating(bool)`, `with_cancel(CancelToken)`, `with_sleep(fn(Duration))`. Private fields, `Clone`, `Debug`.

**C-011 Classification.** `retry::is_retryable(&Error) -> bool` is true exactly for `Error::Ocx(doc)` with `doc.error.retryable == true` and for `Error::Exited { status: Some(75), .. }`. It is false for every other variant, including `Cancelled`, `TimedOut`, `Spawn` and `Decode`. It never reads `error.message`.

**C-012 Run.** `RetryPolicy::should_retry(&self, err: &Error) -> bool` is true only when C-011 holds and the error's command passes C-014: `doc.command` for `Error::Ocx`, `command` for `Error::Exited`. `retry::run<T>(policy: &RetryPolicy, call: impl FnMut() -> Result<T, Error>) -> Result<T, Error>` calls `call` at most `attempts` times and retries exactly when `should_retry` is true. `Ok` returns at once, including `Ok(Outcome::Failed { .. })` and `Ok(Raw)` with any exit code. The last error returns unchanged.

**C-013 Delay.** `RetryPolicy::delay(&self, retry: u32) -> Duration` for retry `n` (starting at 1) is uniform in `[0, min(max_delay, initial × factor^(n−1))]` with jitter, and exactly that bound without. A fired cancel token during a wait makes `run` return `Err(Error::Cancelled)` within 50 ms, without another call.

**C-014 Command sets.** The sets are the generated `contract::MUTATING` and `contract::PASSTHROUGH`; every name in them is in `contract::COMMANDS`. `exec` and `launcher exec` are passthrough. `package push` is mutating. A passthrough command is never retried. A mutating command is retried only with `with_mutating(true)`. A command outside `contract::COMMANDS`, or an empty one, is never retried.

### 4. Bootstrap (feature `bootstrap`)

**C-015 Options.** `bootstrap::Options::new()` with setters `with_version`, `with_channel(Channel)`, `with_dist_url`, `with_mirror_url`, `with_ca_bundle(OsString)`, `with_min_version`, `with_cache_dir`, `with_force(bool)`, `with_environment(Vec<(OsString, OsString)>)`. Each value resolves as explicit setter, then `OCX_INSTALL_VERSION`, `_DIST_URL`, `_MIRROR_URL`, `_CA_BUNDLE`, `_FORCE` from the environment snapshot, then the default. Default dist URL `https://setup.ocx.sh/dist.json`. `OCX_INSTALL_QUIET`, `_PRINT_PATH`, `_NO_SMOKETEST`, `_DOWNLOADER`, `_REPO`, `_NO_SETUP` and `OCX_NO_MODIFY_PATH` are accepted and ignored by design.

**C-016 Discover.** `bootstrap::discover(&Options) -> Result<Found, Error>` tries `OCX_BINARY_PIN`, then the first `ocx[.exe]` on `PATH`, then the cache, newest version first. Every candidate is made absolute before `Ocx::new`. It never opens a network connection. A rejected pin returns `Error::PinRejected` at once; a pin ending in `.bat` or `.cmd`, in any case, is rejected without a spawn. A rejected `PATH` or cache candidate is skipped. No acceptable candidate returns `Error::NotFound` listing each rejected path and reason.

**C-017 Ensure.** `bootstrap::ensure(&Options) -> Result<Found, Error>` runs `discover` unless `force`. It downloads only on `NotFound` or `force`; `PinRejected` propagates and no download happens. The download version is the explicit version, else the channel's latest row when a channel was set, else `TESTED_OCX`.

**C-018 Acceptance.** A candidate is accepted when `Ocx::new(path)` succeeds, `handshake()` succeeds, the contract map matches (C-039), the core `X.Y.Z` of `handshake.version` is at least `min_version` when set, and it equals an explicitly requested version when one was set. Pre-release and build parts are ignored on both sides. An unparsable version rejects the candidate with a reason.

**C-039 Contract-map match.** The handshake's `contract.errors` equals `contract::ERRORS`. Every `(name, version)` of `contract::COMMANDS` and `contract::REPORTS` appears in the handshake's `commands` and `reports` maps with the same version. Extra entries in the binary's maps are ignored, because they are additive. A mismatch rejects the candidate; the reason lists each mismatch as subject, expected and found, or "missing".

**C-019 Manifest and download.** Every URL, redirects included, is `https`: the agent sets `https_only(true)` and `max_redirects(5)`, and an `http` URL fails with `Error::NotHttps` before any connection. A dist URL ending in `<64 hex>.json` must hash to that digest. The row is chosen by version and target, msvc standing in for gnullvm. The archive URL is the row URL, or `<mirror>/<tag>/<filename>`. The archive must hash to the row's sha256; a mismatch fails without retry. Caps: manifest 1 MiB, archive 256 MiB. Transport errors, 429 and 5xx retry three times at 1 s then 2 s.

**C-040 Proxy.** Bootstrap reads `HTTPS_PROXY`, `https_proxy`, `ALL_PROXY`, `all_proxy`, `NO_PROXY` and `no_proxy` from the `Options` environment snapshot only. The lower-case name wins when both are set. `HTTPS_PROXY` wins over `ALL_PROXY`. `HTTP_PROXY` is not read, because every URL is `https`. `NO_PROXY` holds comma-separated host suffixes; `*` disables the proxy. ureq never reads the process environment. A proxy URL with an unsupported scheme, such as `socks5`, returns `Error::Proxy` naming the variable.

**C-020 Extraction.** Exactly one regular-file entry named `ocx` (`ocx.exe` on Windows) is read; symlink entries and every other entry are ignored. `tar` entries are iterated and matched by exact path and `entry_type().is_file()`; `zip` entries are looked up in the central directory of `ZipArchive`. `unpack`, `unpack_in`, `extract()` and `ZipStreamReader` are never called. The entry reader stops at 512 MiB through `Read::take`; reaching the cap returns `Error::TooLarge`, and declared sizes are ignored. Zero or several matches return `Error::Archive`. A filename other than `.tar.gz` or `.zip` returns `Error::UnsupportedArchive`. On Unix the binary gets mode `0o755`.

**C-021 Cache.** The install lands at `<root>/ocx-sdk/v1/<version>/<target>/` through a temporary sibling directory and one rename (C-041). A version with a character outside `[0-9A-Za-z.+-]` is refused. A cache hit re-hashes the binary against `source.json`; a mismatch is dropped as C-041 says. The SDK creates `<root>/ocx-sdk` and everything below it with owner-only mode (`0700` on Unix), whatever the umask. On Unix an existing `<root>/ocx-sdk` or `<root>/ocx-sdk/v1` that is a symlink, is not owned by the current user, or is group- or world-writable returns `Error::Cache`. The canonical `<root>` itself is refused with `Error::Cache` on Unix in three cases: it is owned by a uid that is neither the caller nor 0; it is world-writable without the sticky bit, whoever owns it; or it is group-writable without the sticky bit and not owned by the caller (a root owned by uid 0, for one). Everything else is accepted: a caller- or root-owned `0755` or `0700` root, a sticky `1777` or `1775` root such as `/tmp`, and a caller-owned group-writable `0775` root such as `~/.cache` with user-private groups. In a caller-owned group-writable root whose group has other members, the checks of `<root>/ocx-sdk` and the device-and-inode re-check are the whole protection. The reason names the root and says to choose a private directory with `with_cache_dir`; a symlink at `<root>` is resolved once and the target is checked. The read path (`discover`) treats a refused root like any untrusted cache: it skips the cache and goes on to the other sources; `ensure` returns the error. Immediately before a cached or freshly installed binary is handed to the handshake or returned, the SDK re-reads `<root>/ocx-sdk` and compares device and inode with the values seen at the check; a difference is the same refusal. The re-check narrows the window between the check and the run and does not close it: a swap after the re-check and before the exec is not seen. On Windows the SDK refuses a reparse point and checks nothing else: no owner and no ACL, because reading an ACL needs a Windows API dependency that N2 forbids. The default root under `LOCALAPPDATA` is per-user through the system's own ACL; a shared directory passed to `with_cache_dir` is the caller's responsibility.

**C-041 Install rules.**
1. The binary is written into `<root>/ocx-sdk/v1/.tmp-<random>/`, fsynced and closed before any spawn.
2. The smoke test spawns the temp binary. A spawn failing with `ETXTBSY` retries up to 5 times, 50 ms apart.
3. The temp directory is renamed to the target. When the rename fails and the target exists, the run lost a race: it validates the winner by hash and handshake, reuses it, and deletes its own temp directory best-effort.
4. When the rename fails with access denied or a sharing violation and the target is absent, it retries up to 5 times, 100 ms apart. Any other failure returns `Error::Cache`.
5. A mismatched cache entry is renamed aside to `.trash-<random>`, then deleted best-effort; a failed delete, such as a running `ocx.exe`, is ignored. On Windows a rename of the entry directory also fails while a file inside is open or running; for `force` (rule 6) the SDK then replaces the entry's files in place, in this order: (a) the entry's source record is deleted first, so no reader adopts the entry from here on; (b) the old binary is renamed to a unique `.trash-<unique>-ocx.exe` in the same directory; (c) the new binary is renamed in from staging, with the sharing-violation retry of rule 4; (d) the source record is written last. A failure in (a) to (d) returns `Error::Cache` naming the step; a failure after (a) leaves the entry without a source record, which no reader adopts. The sweep at the start of `ensure` also removes `.trash-*` files inside entry directories older than the leftover bound; a file still in use is skipped.
6. `force` never writes into an existing entry while the directory can be renamed. It installs under a fresh temporary name, renames the old entry aside as in rule 5, then renames the new one in; where that rename is blocked (Windows, running binary) rule 5 replaces the files in place.
7. Several threads and processes installing at once all succeed with one directory, on Linux, macOS and Windows.
8. A failed handshake on an entry this call placed or adopted is "the entry changed", not `Incompatible`, when the binary or the source record is gone or the directory at the path is no longer the one this call placed. The directory is known by device and inode, and by the source record's inode and modification time in nanoseconds, since a freed inode can name a later directory. The call then adopts the entry that is there when it is valid for the request, and otherwise installs once more, never forcing again so forcing callers converge. After three rounds `Error::Cache` says the entry kept changing, carries the last handshake failure in its reason text and tells the caller to retry; `Incompatible` stays for a binary that exists in the same directory and answers wrongly.

**C-022 Found.** `Found::path()`, `version()`, `source() -> Source` (`Pin`, `Path`, `Cache`, `Download`; `#[non_exhaustive]`). `Found::into_ocx(self) -> Ocx` reuses the handshake already run. It adds `OCX_EXTRA_CA_CERTS` from the bootstrap CA bundle when one was used and the snapshot lacks that variable.

**C-023 Errors.** `bootstrap::Error` is `#[non_exhaustive]` with `NotFound`, `PinRejected`, `Incompatible`, `NotHttps`, `UrlCredentials`, `CaBundle`, `Network`, `Proxy`, `Http`, `Manifest`, `NoRelease`, `ChecksumMismatch`, `TooLarge`, `UnsupportedPlatform`, `UnsupportedArchive`, `Archive`, `Cache`, `Io`. `Incompatible` has the generated `Error` as `source()`; `Network`, `Io` and `Archive` have theirs. `Display` names the URL or path and the next action. `UrlCredentials` (a URL that carries user information is refused and printed without it) and `CaBundle` (the configured CA bundle cannot be read or parsed) were added in review.

**C-024 No machine change.** Bootstrap writes only below the cache root, never sets a process environment variable, and spawns only `ocx --format json version` on candidates. It never runs `ocx self setup` or `ocx config setup`.

### 5. Timeout (`ic-sdkgen-timeout`, first batch)

**C-025 Per-call timeout.** With `Limits::timeout = Some(d)`, a call still running after `d` is interrupted, its process tree is killed after `cancel_grace`, and it returns `Err(Error::TimedOut)`. A grandchild of the call does not survive and does not hold stdout open. `retry::is_retryable` is false for it. `None` keeps today's behaviour. The first publish waits for this contract.

## Scenarios

| ID | Given | When | Then | Contracts | Test |
|---|---|---|---|---|---|
| S-001 | `ocx` 0.7.0 on `PATH`, default build | `Ocx::discover()?` then a command | Runs; errors: none on `PATH` gives `Error::BinaryNotFound`, a skewed binary gives `ContractMismatch` | C-001, C-004 | `integration::discover_runs_a_command` |
| S-002 | No `ocx`, feature `bootstrap`, fixture server | `bootstrap::ensure(&Options::new())` | Downloads `TESTED_OCX`, verifies, installs in the cache, returns `Source::Download`; errors: `ChecksumMismatch`, `NotHttps`, `NoRelease` | C-017, C-019, C-020, C-021 | `bootstrap::ensure_downloads_and_caches` |
| S-003 | Offline CI with `OCX_BINARY_PIN` set | `bootstrap::discover` then `Session::new().var(env::OCX_OFFLINE, "1").var(env::OCX_FROZEN, "1").apply(..)` | No connection opened; child sees `OCX_OFFLINE=1` and `OCX_FROZEN=1`; error: a pinned binary below the floor gives `PinRejected` | C-016, C-006, C-007 | `bootstrap::discover_never_connects`, `session_apply_sets_offline_and_frozen` |
| S-004 | `package pull` fails twice with exit 75 and a document | `retry::run(&RetryPolicy::default(), \|\| ocx.package_pull(&args))` | Third attempt's result returns; errors: exit 69 returns at once; cancel during the wait gives `Cancelled` | C-011, C-012, C-013 | `retry_retries_retryable_until_success` |
| S-005 | Mutating push fails with exit 75 | `retry::run` with the default policy, then with `with_mutating(true)` | Default: one attempt; opt-in: retried; `exec` never retried; the command comes from the error, never from the caller | C-012, C-014 | `retry_mutating_needs_opt_in`, `retry_never_retries_passthrough` |
| S-006 | `ocx-previous` binding (0.6.x) | Integration suite with `OCX_SDK_TEST_EXPECT=refuse` | Every command returns `ContractMismatch` or `Unsupported` before running | C-018 | `integration::older_binding_is_refused` |
| S-007 | Upstream adds an optional report field and an optional flag; negative control adds a required positional | Regenerate from the vendored base contract changed with `--contract`, bump patch | Additive: `cargo semver-checks` reports no break and `tests/api.rs` still compiles; negative control: a break is reported | C-003, C-004, C-005 | `task sdkgen:additive-proof` |
| S-008 | Several threads and two processes call `ensure` on an empty cache, on Linux, macOS and Windows | All download at once | All return the same path; one directory exists; no `ETXTBSY` or access-denied error escapes | C-021, C-041 | `bootstrap::concurrent_ensure_shares_one_install` |
| S-014 | An `ocx` on `PATH` whose contract map differs from the generated one, feature `bootstrap` | `bootstrap::ensure(&Options::new())` | The `PATH` binary is skipped with the mismatches as reason; `TESTED_OCX` is downloaded; error: `discover` alone returns `NotFound` listing the mismatches | C-016, C-017, C-039 | `bootstrap::skewed_path_binary_is_skipped` |

## Rollout

- **R0, no upstream change.** Render the repo from `../conventions`. The `fleet.toml` entry follows as a would-be issue, because that repository has no grant. Generate `src/generated/` with `cargo run --locked -p ocx_sdkgen -- --lang rust --out <dir>` from a pinned `../ocx` commit; record `sdkgen = "git+https://github.com/ocx-sh/ocx@<sha>"`. Vendor the corpus at the same commit. Build bootstrap: it constructs no `*Args` and reads only public handshake data, so today's generated API suffices. Session and retry wait for R1, because they use generated names, command lists and `Exited.command`. Nothing is published.
- **R1, generator batch in `../ocx`.** `ic-sdkgen-additive`, `ic-sdkgen-surface`, `ic-sdkgen-lint`, both halves of `ic-sdkgen-command-traits`, `ic-sdkgen-env-names`, `ic-sdkgen-timeout`, `ic-sdkgen-msrv`, `ic-adr-n2-bootstrap`. Regenerate from the new commit; build session and retry; add `tests/api.rs` and the `compile_fail` doctests.
- **R2, packaged generator.** `ic-sdkgen-package` lands; the next canary publishes `ghcr.io/ocx-sh/ocx/sdkgen:0.7.0-canary_<timestamp>`. A follow-up commit on this repository binds it in `[group.lint.tools]` by OCI address, switches `task sdkgen:check` to the package and proves byte-identical output. `SDKGEN_CORPUS` then replaces the vendored corpus, which is deleted.
- **R3, first publish (owner's act).** Needs a `0.7.0` row in `dist.json` for `TESTED_OCX` (open question 1) and C-025 in the generated code. The pins move to the `0.7.0_<timestamp>` tags.
- **R4, additive follow-ups.** `ic-corpus-cases`, a `cli.json` mutating marker that replaces the generator-owned table, and `ic-sdkgen-kept-required`; each a patch release.

## Validation

- [ ] `task sdkgen:check` is green and turns red after a one-byte edit in `src/generated/` (C-003).
- [ ] `cargo tree -e normal --no-default-features --depth 1` shows `serde` and `serde_json` only; `cargo deny check bans licenses sources` passes (C-002).
- [ ] `cargo nextest run -E 'test(conformance)'` passes the 35 decode and 8 spawn case floors on Linux, macOS and Windows.
- [ ] `task test:integration` passes for every `ocx.toml` binding with its expectation (S-001, S-006).
- [ ] `cargo nextest run --features bootstrap -E 'binary(bootstrap)'` passes S-002, S-003, S-008 and S-014, including checksum mismatch, `http` refusal and a skewed `PATH` binary.
- [ ] The retry tests pass S-004 and S-005.
- [ ] `session_names_are_public_env_vars` passes (clause 6).
- [ ] The MSRV jobs build on the declared `rust-version` with `--all-features --locked`, and resolve without the lock (C-042).
- [ ] `task sdkgen:additive-proof` (S-007): `cargo semver-checks` reports the synthetic additive regeneration non-breaking and the negative control breaking.
- [ ] `tests/api.rs` compiles, the generated root names are disjoint from the hand modules (C-038), and the `compile_fail` doctests fail to compile, as intended (C-001, C-004).
- [ ] A call with `Limits::timeout` set returns `TimedOut` and leaves no grandchild running (C-025); the first publish waits for it.

## Deliberately left out

- An async API, and any tokio adapter (non-goal; S-004's helpers serve an async loop).
- Hand-written per-command builders or traits (clause 10; D2 makes them generated).
- Stripping ambient variables such as `OCX_NO_VERIFY` from children, which the Python SDK does; the generated spawn passes the parent through, and changing that is a family decision.
- A local-file manifest source, `.tar.xz`, a signature check on the binary (`fu-binary-signature`), a libc override, SOCKS proxies and `SSL_CERT_FILE`.
- Retry-After handling, a total deadline across retries, and a per-request bootstrap timeout knob (fixed internal values).
- Computing registry slugs for auth variable names.
- Getters on argument structs and a way to clear an optional argument.

## Open questions

- [NEEDS CLARIFICATION: Does the first crates.io publish wait for the `ocx` 0.7.0 release?] Recommended: yes — `TESTED_OCX` must name a `dist.json` row, and canaries are not in `dist.json`.
- [NEEDS CLARIFICATION: Does `../conventions` `baseline_check.py` accept a `0.7.0-canary_<timestamp>` pin in `ocx.toml`?] Recommended: extend `check_ocx` and the Renovate regex to accept `X.Y.Z-canary_<14 digits>` for `ocx.sh/ocx/*` packages — the discussion settles canary pins, and the alternative is a second unpinned path.

## Links

- `.agents/discussions/sdk-family-contract.md`
- `.agents/research/discover_generated_crate.md`, `discover_sdkgen_release.md`, `discover_conventions_render.md`, `discover_docs_and_lore.md`
- `../ocx/.claude/artifacts/adr_ocx_interface_contract.md` (N2, Zero-dependency exceptions, break table)
- `../ocx/.claude/artifacts/plan_ocx_interface_contract.md` (X4, C-038)
- Rust 1.88.0 release post, let-chains: https://blog.rust-lang.org/2025/06/26/Rust-1.88.0/

## Changelog

| Date | Author | Change |
|---|---|---|
| 2026-12-15 | architect worker | Initial draft |
| 2026-12-15 | plan fix round | Review panel applied: D2 required arguments in `new` with private fields; D3 `var` and `secret` over generated names; D4 timeout and process-tree kill in R1; D5 retry classifies on the error; D6 contract-map adoption, install rules, proxy, trust, archive limits; D8 baseline, MSRV and required-ness; D9 wrapper and harness rationale; C-038 to C-041, S-014 |
