# Discussion: OCX SDK family — layers, bootstrap contract and AI rules

State: handed-off → loop · Updated: 2026-12-15
Ratified: 2026-12-15 → loop
Settled: 60 settled, 0 tentative, 0 open
Confidence: ratified by the owner on 2026-12-15 through a selection prompt, the form the owner asked for; the question budget of 10 was lifted at the owner's request (13 asked). Recon of 2026-12-14 backs the decisions: 133 claims re-checked, 94 confirmed, 34 corrected, 5 unverifiable.

## Intent

Start `ocx-sdk-rust` as a new project on the same stack as the sibling `ocx`
repository, and use it to settle how the whole OCX SDK family is built and
maintained. OCX already has an SDK generator; a Python SDK exists and will
probably be rebuilt; more SDKs follow. The owner wants AI rules that state
which values and constraints every SDK holds, so the SDKs stay consistent as
they multiply. Outcome shape: a plan, entered only on the owner's explicit
word.

## Non-goals

- A thick abstraction layer. "It's just an SDK": higher-level features stay
  small.
- Rebuilding the Python SDK, a Python or Java backend in `ocx-sdkgen`, or a Java SDK. All are follow-up plans.
- Moving `ocx-mirror` onto the crate (work package X5).
- A 1.0 release and its criteria.
- Hand-written per-command builders or traits. Per-command ergonomics are a generator feature.
- A signature check on the downloaded binary. No installer has one; it is a family-wide follow-up.
- An async API and a Bazel build.
- Merges, releases, publishing to crates.io and the trusted-publishing setup. These stay the owner's acts.

## Requirements

- [settled · human] The project uses the same stack as the sibling `ocx` project.
- [settled · human] A set of AI rules states how the SDKs are maintained and which values and constraints each SDK holds.
- [settled · human] Every SDK has a native serialization and deserialization layer.
- [settled · human] Every SDK has a bootstrap entry point that supports what the `www-setup` project supports (a mirror, a different dist URL, a managed config, frozen mode, patches), or adopts the environment already present.
- [settled · human] Language-specific features and higher-level abstractions build on the native layer. Examples: Python's retry strategy that interprets the exit code per the OCX specification; Rust traits or builders for specific commands.
- [settled · human] The Python SDK's existing values are an input, and its bootstrap surface is checked for completeness.
- [settled · human] The design is future-proof: more SDKs and an evolving contract.
- [settled · human] The SDK's API is stable. The owner notes the `ocx` interface was just frozen, and leaves the design details to the agent (said on 2026-12-15).
- [settled · human] The solution is stable and mature and does not break often; a cheap, fast solution is not wanted (said on 2026-12-15).
- [settled · human] The project ships documentation built on the website template, integrated into the existing OCX site.
- [settled · human] The project follows the `../conventions` repository.
- [settled · human] An `ocx.toml` loads the `ocx` 0.7.0 canary. The tests use that binary, and the same file later carries several `ocx` versions to test against (said on 2026-12-15).
- [settled · human] The generator is obtained by its OCI address, `ghcr.io/ocx-sh/ocx/sdkgen` (said on 2026-12-15).
- [settled · human] The lore bundles the owner installed in this repository (`rust-essentials`, `code-docs-essentials`, `ci-essentials`, `docs-essentials`, `ux-essentials`, see `grimoire.toml`) are design context for the plan.

## Decisions

Positions ratified on 2026-12-15.

- [settled · human] The repository builds with cargo only for now, without Bazel (said on 2026-12-15). The owner had `bazel-essentials` removed from `grimoire.toml`; the conventions answer is `bazel = false`.
- [settled · human] Scope: four repositories, `ocx-sdk-rust` as lead, with `../ocx`, `../grimoire-lore` and `../conventions`. Chosen from three options on 2026-12-15, replacing the first pick of the Rust SDK and rules only.
- [settled · human] Generator pairing: the `ocx` canary workflow also publishes sdkgen under the same `0.7.0-canary_<timestamp>` tag, and this repository pins generator and binary by that tag. Chosen from three options on 2026-12-15.
- [settled · human] The crate stays at 0.x for now; this plan sets no 1.0 criteria. Chosen from three options on 2026-12-15.
- [settled · human] Every SDK reads `OCX_BINARY_PIN` to find an explicit binary; the Python SDK switches from `OCX_SDK_EXE` in its rework. Chosen from three options on 2026-12-15.
- [settled · human] Bootstrap verifies the sha256 from the manifest, as the installers do, and supports a pinned `dist/<sha256>.json` snapshot. A signature check is a family-wide follow-up. Chosen from three options on 2026-12-15.
- [settled · human] The next SDKs after Rust are the Python rework and Java (answered on 2026-12-15).
- [settled · human] The Rust provision module sits behind an off-by-default cargo feature of the one crate. The default build stays serde-only and adopts an existing binary. This needs a documented exception to principle N2. Chosen from four options on 2026-12-15.
- [settled · human] The family rules live in a `../grimoire-lore` bundle, one rule plus a reference skill, that every SDK repository installs. Chosen from three options on 2026-12-15; it also confirms that "the law" meant "the lore".
- [settled · agent] An SDK has two surfaces, not one bootstrap. Provision obtains or adopts the binary: version, channel, dist URL with a sha256 pin, archive mirror, CA bundle, cache directory, force, minimum version. Session config steers the binary: offline, frozen, managed config, patches, patch snapshot, registry mirrors, auth, home. Session config is passed through as environment or global flags and never reimplemented.
- [settled · agent] The Rust SDK is one published crate. The `ocx-sdkgen` output is committed unchanged as a generated module and held by a regenerate-and-diff gate. Hand-written code is the provision module and the idiom layer (retry, builders or traits) only. The generated files use no `crate::` path and already compile as a nested module in `../ocx/crates/ocx_sdkgen/tests/conformance.rs`, so no generator change is needed.
- [settled · agent] Family retry rule: retry only when the error document says `retryable` (exit 75). A mutating command is not retried by default. A child process run through exec or spawn is never retried.
- [settled · agent] Family version rule: refuse before spawn when the contract version differs or the binary is below the generated minimum. The generated Rust runtime already does this; Python on main only enforces a floor.
- [settled · agent] Stack: the `conventions` copier template plus what a published crate needs (cargo-deny, nextest, a release workflow with crates.io trusted publishing). The repository builds with cargo only.
- [settled · agent] Every clause of the family rule names the check that enforces it: the conformance corpus, the spawn cases, the regenerate diff, or "none yet".

Draft family rule, ten clauses, each with its check:

- [settled · agent] 1. Wrapper only. The SDK drives the `ocx` binary and holds no OCX logic of its own. Check: review.
- [settled · agent] 2. Generated wire and process layer. Types, commands, exit tables, spawn and the handshake come from `ocx-sdkgen` and are never edited by hand. Check: a regenerate-and-diff gate. The Python SDK is exempt until the generator has a Python backend.
- [settled · agent] 3. Decode by the corpus: unknown enum and union values are kept, unknown properties ignored, optional fields left unset, integers exact to 2^53−1, a schema-version mismatch refused. Check: `../ocx/crates/ocx_schema/contract/conformance/` run in CI.
- [settled · agent] 4. Spawn by the table: no shell, the environment built as the spawn cases say, secrets on stdin, bounded output, cancellation. Check: `../ocx/crates/ocx_schema/contract/conformance/spawn/cases.json`.
- [settled · agent] 5. Refuse on version skew before spawn. Check: a handshake test, Rust-only today.
- [settled · agent] 6. Two surfaces. Provision and session config are separate APIs. Session settings carry the names `ocx` uses and pass through unparsed. Check: the generated environment manifest.
- [settled · agent] 7. Provision adopts an existing binary first and downloads only on an explicit call. It reads the manifest, verifies sha256, uses https only, honours the `OCX_INSTALL_*` grammar, and never changes the machine: no `ocx self setup`, PATH or profile edit. Check: a parity file against the `../www-setup` knob list.
- [settled · agent] 8. Errors branch on the exit code and the detail slug, never on the message. Unknown codes and slugs are tolerated. Check: the corpus error cases.
- [settled · agent] 9. Retry only what the wire marks `retryable`. A mutating command is not retried by default; a child run through exec or spawn never is. The defaults are shared. Check: none yet.
- [settled · agent] 10. Thin idiom layer. Hand-written code holds cross-cutting behaviour only (provision, session config, retry) and uses only the generated public API. Per-command ergonomics such as builders are a generator feature, requested upstream. The default build has no third-party runtime dependency beyond the documented exceptions. Check: a dependency gate on the default-features build.
- [settled · agent] 11. Stable API. A contract change the `ocx` ledger calls additive is a non-breaking SDK release in every language; a ledgered break is a major release. The hand-written public API is small and can grow without a break (non-exhaustive types, construction through defaults and setters). Check: an API-diff gate against the last release, `cargo-semver-checks` for Rust.

Stability, decided under the owner's delegation:

- [settled · agent] Before the first publish, `ocx-sdkgen` emits `#[non_exhaustive]` on the generated report and argument structs and adds setter methods on the argument structs. Today a new output field or a new optional flag is additive in the contract and a semver-major break in Rust. The change is cheapest now: no crate is published and no consumer exists. It is the one `ocx` work item this scope adds, and it is where the owner's builder idea lands, generated and not hand-written.
- [settled · agent] The crate version follows semver on its own line, independent of the `ocx` version. Each release records the `ocx-sdkgen` digest it was generated with and the minimum `ocx` it accepts.
- [settled · agent] What the four-repository scope holds. In `../ocx`: the canary workflow publishing sdkgen beside the CLI; the additive-safe generator output above; a narrower public surface for the generated `spawn` and `wire` internals; the conformance corpus shipped inside the `ocx.sh/ocx/sdkgen` package, so one digest pins generator, contract and corpus (the package holds only `metadata.json` and the trust policy today); language-neutral cases for the handshake refusal and the retry classification, so clauses 5 and 9 gain a check; a `website/src/content/docs/integration/rust.mdx` page. In `../grimoire-lore`: the family bundle. In `../conventions`: the `fleet.toml` entry. The Python rebuild and a Python generator backend stay follow-up plans.
- [settled · agent] Stability policy for the crate. An API-diff gate (`cargo-semver-checks`) runs on every pull request. The crate declares a minimum supported Rust version below the pinned toolchain and tests it in CI; raising it is a minor release named in the changelog. A removed API is deprecated for at least one minor release first.
- [settled · agent] The house rule `rust-cargo` selects for a workspace that ships binaries. A published library deviates in named places, recorded in a repository-local rule: a tested minimum Rust version (against TOOL-02), no ship profile, musl or SBOM rows (REL-01, REL-03, REL-04), and crates.io trusted publishing kept (REL-06). The dependencies of the `bootstrap` feature are chosen from `.claude/skills/rust-cargo-reference/crates-of-record.md`.
- [settled · agent] Repository baseline: the `../conventions` copier template with the answers of `../ocx-sdk-python` adapted: profile `full`, languages `rust`, `deep_os` Linux, macOS and Windows, `theme_bundle` true, and `site = { dir = "site", dist = "site/dist", deploy = true, path = "/integrations/rust" }`. This replaces the earlier "model on `../ocx-dist`, no site" position.
- [settled · agent] Documentation: an Astro Starlight site under `site/` with the `ocx-theme` bundle, deployed at `/integrations/rust` as the Python SDK's is at `/integrations/python`. The `docs-plan` skill produces the page inventory before any page is written. Pages carry `doc_type` and `doc_tier` declarations and pass the `docs-quality` gate; every runnable example is a compiled doctest or example. The API reference lives on docs.rs.
- [settled · agent] Test binary. `ocx.toml` binds `ocx` in `[group.test.tools]` to an exact canary build tag, `ocx.sh/ocx/cli:0.7.0-canary_20261214191621` at the time of writing, never the rolling `0.7.0-canary` tag, as `../ocx-mirror/ocx.toml` does. Each further version is a named binding in the same group (`ocx-previous = "ocx.sh/ocx/cli:<version>_<timestamp>"`, as `../ocx/ocx.toml` does). The integration suite resolves every binding to a path, hands it to `Ocx::new`, and runs once per binding. Only the newest three canaries are kept, so the pin moves to the released `0.7.0_<timestamp>` tag as soon as it exists.
- [settled · agent] The provision surface is named `bootstrap` in every SDK (`bootstrap::ensure`, as the Python SDK's `bootstrap.ensure`), and the shared concepts keep one name across languages: discover, session config, retry policy.

## Assumptions

- [settled · recon] The Rust SDK wraps the `ocx` binary as a subprocess. `ocx-sdkgen` emits the whole crate: 9 files, about 20,000 lines, marked "do not edit": types, 76 command argument structs with one function per command, exit and error tables, the environment manifest, contract versions, discovery (`OCX_BINARY_PIN`, then PATH), spawn, the version handshake and error mapping. It emits no retry, no bootstrap, no async and no fluent builder. See `.agents/research/research_sdkgen_and_contract.md`.
- [settled · recon] This repository is work package X4 (contract C-038) of `../ocx/.claude/artifacts/plan_ocx_interface_contract.md`: regenerate with the pinned `ocx-sdkgen` (by digest, under a trust policy), run the conformance corpus and an integration suite, publish to crates.io by trusted publishing. X4 is marked "blocked: grant". `ocx-mirror` is the first consumer (X5).
- [settled · recon] Principle N2 of `../ocx/.claude/artifacts/adr_ocx_interface_contract.md` allows an SDK no third-party runtime dependency beyond documented exceptions; for Rust those are serde and serde_json. Rust has no standard-library HTTP, TLS, SHA-256 or archive support, so a native provision module needs a further exception.
- [settled · recon] `www-setup` has no frozen, patches or offline input. Its inputs cover binary acquisition only: `OCX_INSTALL_VERSION`, `OCX_INSTALL_DIST_URL`, `OCX_INSTALL_MIRROR_URL`, `OCX_INSTALL_CA_BUNDLE`, `OCX_INSTALL_FORCE`, `OCX_INSTALL_NO_SETUP` and a few more, plus four embedded placeholders. Managed config, frozen, patches, offline and registry mirrors are settings of `ocx` itself. See `.agents/research/research_bootstrap_surface.md`.
- [settled · recon] The Python SDK is hand-written throughout; `ocx-sdkgen` has no Python backend. Its provision API (`bootstrap.ensure`) covers the installer grammar. Against the binary it lacks a field for the patch snapshot and for patches, accepts no inline PEM, does not hand the CA bundle to the child, and reads `OCX_SDK_EXE` where the generated Rust reads `OCX_BINARY_PIN`. Its exit-code table still lists the retired codes 82 to 86. See `.agents/research/research_python_sdk_inventory.md`.
- [settled · recon] The error document carries `error.retryable`, true exactly when the kind is `temp_fail` (exit 75). No caller-side backoff schedule is specified anywhere. See `.agents/research/research_exit_codes_and_config_surface.md`.
- [settled · recon] No SDK-family rule or bundle exists in `../grimoire-lore`, `../conventions` or `../ocx`. The Python SDK keeps its invariants in its own `agent-config/architecture.md`. `ocx-sdk-rust` has no entry in `../conventions/fleet.toml`. See `.agents/research/research_governance_and_stack.md`.
- [settled · recon] The language-neutral corpus in `../ocx/crates/ocx_schema/contract/conformance/` covers decoding and the spawn environment only. Argument building, the handshake, output limits, cancellation, retry and provision have no language-neutral cases.
- [settled · recon] In the generated Rust golden (`../ocx/crates/ocx_sdkgen/tests/golden/rust/`), the 90 enums in `types.rs` and the `Error` enum carry `#[non_exhaustive]`. The 190 structs in `types.rs` and the 77 argument structs in `commands.rs` have all-public fields and do not. The ADR's break table lists a new output field and a new optional flag as additive, with no ledger entry and no version bump.
- [settled · recon] `../ocx/Cargo.toml` is at version 0.7.0 and `../ocx/crates/ocx_schema/contract/ledger.toml` holds 404 entries against the v0.6.8 baseline, so 0.7.0 is the frozen interface the SDK targets. On 2026-12-15 `ocx --remote index list ocx.sh/ocx/cli` shows the rolling `0.7.0-canary` tag and three builds, the newest `0.7.0-canary_20261214191621`; the local index was stale. `ocx.sh/ocx/sdkgen` is in neither index, but the package is published at its OCI address: `ghcr.io/ocx-sh/ocx/sdkgen` carries `0.6.6`, `0.6.7` and `0.6.8` with their build tags, and no `0.7.0-canary` build.
- [settled · agent] `ocx-mirror-sdk` is not a family member: it is a Python SDK for mirror generator scripts, not for the `ocx` CLI.

## Threads

- closed: how much of the Rust SDK is generated. All of the wire and process layer; see Assumptions.
- closed: whether bootstrap parity with `www-setup` forces a copy of every `ocx` setting. It does not; see the two-surface position in Decisions.
- closed: scope of the coming plan. The Rust SDK and the family rules; see Decisions.
- closed: how the Rust provision module obtains HTTP, TLS, SHA-256 and archive support under principle N2. An off-by-default cargo feature; see Decisions.
- closed: where the family rules live. A `../grimoire-lore` bundle; see Decisions.
- closed: the draft rule. The owner said it would work and left the design to the agent; clause 11 on stability was added after that. The clauses stay tentative until the restate.
- closed: clause 10 moves the owner's example of hand-written builders or traits for specific commands to the generator. The hand-written Rust layer holds bootstrap, a typed session config and retry. The owner did not object.
- closed: whether the generator change for additive-safe Rust rides in this plan. It does, as one of the `../ocx` steps of the federated plan; see Decisions.
- closed: whether the repository builds with Bazel. Cargo only for now; see Decisions.

## Research

- `.agents/research/research_sdkgen_and_contract.md`
- `.agents/research/research_exit_codes_and_config_surface.md`
- `.agents/research/research_python_sdk_inventory.md`
- `.agents/research/research_bootstrap_surface.md` (includes the parity matrix)
- `.agents/research/research_governance_and_stack.md` (includes the completeness critic's open gaps)
- `.agents/research/research_sdk_family_prior_art.md`

## Related

- `../ocx/crates/ocx_sdkgen/` — the SDK generator (IR, Rust backend, compat checker).
- `../ocx/crates/ocx_schema/contract/` — contract baseline (`cli.json`, `errors.json`, `reports.json`) and the language-neutral conformance corpus.
- `../ocx/.claude/artifacts/adr_ocx_interface_contract.md`, `system_design_ocx_interface_contract.md`, `plan_ocx_interface_contract.md` — the governing design record; this repository is its work package X4.
- `../ocx/packaging/sdkgen/trust-policy.toml` — the trust policy an SDK repository pins.
- `../ocx/crates/ocx_exit/` — exit-code taxonomy.
- `../ocx-sdk-python/` — the existing Python SDK; `agent-config/architecture.md` holds its invariants, `.claude/artifacts/sdk-design.md` its design record.
- `../www-setup/`, `../setup-ocx/`, `../devcontainer-features/`, `../rules_ocx/` — the installers and their option surface.
- `../conventions/`, `../grimoire-lore/` — repository template and distributed AI rules.

## Open questions


- [NEEDS CLARIFICATION: Does the generated module pass the house lint gate (`pedantic`, LINT-05), given LINT-17 forbids a module-level suppression?]
  Recommended: measure it in the plan's first step and fix findings in the generator — a carve-out in this repository would be re-applied at every regeneration.

- [NEEDS CLARIFICATION: Where do the retry defaults (attempts, backoff, cap) and the list of mutating commands live as data?]
  Recommended: defaults in the family rule, taken from the Python SDK (3 attempts, 1 s base, factor 2, 30 s cap, full jitter); a per-command marker in `cli.json` as an upstream follow-up.

## Verification

The work is done when each line below can be observed.

- `ocx-sdk-rust` renders from the `../conventions` template with no drift, and `../conventions/fleet.toml` lists it.
- CI regenerates the crate's generated module with the pinned `ghcr.io/ocx-sh/ocx/sdkgen` digest and the diff is empty.
- The conformance corpus and the spawn cases pass against the generated module on Linux, macOS and Windows.
- The integration suite passes against every `ocx` binding in `ocx.toml`, starting with `ocx.sh/ocx/cli:0.7.0-canary_20261214191621` or its successor.
- The default-features build depends on serde and serde_json only; `cargo deny check bans licenses sources` passes.
- With the `bootstrap` feature, `bootstrap::ensure` installs a pinned `ocx` from a `dist.json` manifest, from a mirror, and from a pinned `dist/<sha256>.json` snapshot, and refuses a checksum mismatch and a non-https URL.
- A retry test shows a `retryable` error retried by the default policy and a mutating command not retried.
- `cargo-semver-checks` runs on pull requests, and the declared minimum Rust version builds in CI.
- Adding an optional field to a report and an optional flag to a command in the contract regenerates to a crate that `cargo-semver-checks` reports as non-breaking.
- The family bundle is published from `../grimoire-lore` and installed here through `grimoire.toml`; each of its eleven clauses names its check.
- The documentation site builds, passes the `docs-quality` gate, and is reachable under `/integrations/rust`; `../ocx/website/src/content/docs/integration/rust.mdx` links to it.
