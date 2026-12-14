# Discussion: OCX SDK family — layers, bootstrap contract and AI rules

State: active · Updated: 2026-12-15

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

## Requirements

- [tentative · human] The project uses the same stack as the sibling `ocx` project.
- [tentative · human] A set of AI rules states how the SDKs are maintained and which values and constraints each SDK holds.
- [tentative · human] Every SDK has a native serialization and deserialization layer.
- [tentative · human] Every SDK has a bootstrap entry point that supports what the `www-setup` project supports (a mirror, a different dist URL, a managed config, frozen mode, patches), or adopts the environment already present.
- [tentative · human] Language-specific features and higher-level abstractions build on the native layer. Examples: Python's retry strategy that interprets the exit code per the OCX specification; Rust traits or builders for specific commands.
- [tentative · human] The Python SDK's existing values are an input, and its bootstrap surface is checked for completeness.
- [tentative · human] The design is future-proof: more SDKs and an evolving contract.
- [tentative · human] The SDK's API is stable. The owner notes the `ocx` interface was just frozen, and leaves the design details to the agent (said on 2026-12-15).

## Decisions

Working positions, none ratified.

- [tentative · human] Scope of the coming plan: the Rust SDK and the family rule set. The Python rebuild, a Python backend in `ocx-sdkgen` and contract additions in `ocx` are follow-up plans. Chosen from three options on 2026-12-15.
- [tentative · human] The Rust provision module sits behind an off-by-default cargo feature of the one crate. The default build stays serde-only and adopts an existing binary. This needs a documented exception to principle N2. Chosen from four options on 2026-12-15.
- [tentative · human] The family rules live in a `../grimoire-lore` bundle, one rule plus a reference skill, that every SDK repository installs. Chosen from three options on 2026-12-15; it also confirms that "the law" meant "the lore".
- [tentative · agent] An SDK has two surfaces, not one bootstrap. Provision obtains or adopts the binary: version, channel, dist URL with a sha256 pin, archive mirror, CA bundle, cache directory, force, minimum version. Session config steers the binary: offline, frozen, managed config, patches, patch snapshot, registry mirrors, auth, home. Session config is passed through as environment or global flags and never reimplemented.
- [tentative · agent] The Rust SDK is one published crate. The `ocx-sdkgen` output is committed unchanged as a generated module and held by a regenerate-and-diff gate. Hand-written code is the provision module and the idiom layer (retry, builders or traits) only. The generated files use no `crate::` path and already compile as a nested module in `../ocx/crates/ocx_sdkgen/tests/conformance.rs`, so no generator change is needed.
- [tentative · agent] Family retry rule: retry only when the error document says `retryable` (exit 75). A mutating command is not retried by default. A child process run through exec or spawn is never retried.
- [tentative · agent] Family version rule: refuse before spawn when the contract version differs or the binary is below the generated minimum. The generated Rust runtime already does this; Python on main only enforces a floor.
- [tentative · agent] Provision reads the `dist.json` manifest and verifies the inline sha256, as the installers, `rules_ocx` and the Python SDK do. No consumer verifies a signature today.
- [tentative · agent] Stack: the `conventions` copier template, profile `full`, language rust, with `../ocx-dist` as the model, plus what a published crate needs (cargo-deny, nextest, a release workflow with crates.io trusted publishing). No Bazel.
- [tentative · agent] Every clause of the family rule names the check that enforces it: the conformance corpus, the spawn cases, the regenerate diff, or "none yet".

Draft family rule, ten clauses, each with its check:

- [tentative · agent] 1. Wrapper only. The SDK drives the `ocx` binary and holds no OCX logic of its own. Check: review.
- [tentative · agent] 2. Generated wire and process layer. Types, commands, exit tables, spawn and the handshake come from `ocx-sdkgen` and are never edited by hand. Check: a regenerate-and-diff gate. The Python SDK is exempt until the generator has a Python backend.
- [tentative · agent] 3. Decode by the corpus: unknown enum and union values are kept, unknown properties ignored, optional fields left unset, integers exact to 2^53−1, a schema-version mismatch refused. Check: `../ocx/crates/ocx_schema/contract/conformance/` run in CI.
- [tentative · agent] 4. Spawn by the table: no shell, the environment built as the spawn cases say, secrets on stdin, bounded output, cancellation. Check: `../ocx/crates/ocx_schema/contract/conformance/spawn/cases.json`.
- [tentative · agent] 5. Refuse on version skew before spawn. Check: a handshake test, Rust-only today.
- [tentative · agent] 6. Two surfaces. Provision and session config are separate APIs. Session settings carry the names `ocx` uses and pass through unparsed. Check: the generated environment manifest.
- [tentative · agent] 7. Provision adopts an existing binary first and downloads only on an explicit call. It reads the manifest, verifies sha256, uses https only, honours the `OCX_INSTALL_*` grammar, and never changes the machine: no `ocx self setup`, PATH or profile edit. Check: a parity file against the `../www-setup` knob list.
- [tentative · agent] 8. Errors branch on the exit code and the detail slug, never on the message. Unknown codes and slugs are tolerated. Check: the corpus error cases.
- [tentative · agent] 9. Retry only what the wire marks `retryable`. A mutating command is not retried by default; a child run through exec or spawn never is. The defaults are shared. Check: none yet.
- [tentative · agent] 10. Thin idiom layer. Hand-written code holds cross-cutting behaviour only (provision, session config, retry) and uses only the generated public API. Per-command ergonomics such as builders are a generator feature, requested upstream. The default build has no third-party runtime dependency beyond the documented exceptions. Check: a dependency gate on the default-features build.
- [tentative · agent] 11. Stable API. A contract change the `ocx` ledger calls additive is a non-breaking SDK release in every language; a ledgered break is a major release. The hand-written public API is small and can grow without a break (non-exhaustive types, construction through defaults and setters). Check: an API-diff gate against the last release, `cargo-semver-checks` for Rust.

Stability, decided under the owner's delegation:

- [tentative · agent] Before the first publish, `ocx-sdkgen` emits `#[non_exhaustive]` on the generated report and argument structs and adds setter methods on the argument structs. Today a new output field or a new optional flag is additive in the contract and a semver-major break in Rust. The change is cheapest now: no crate is published and no consumer exists. It is the one `ocx` work item this scope adds, and it is where the owner's builder idea lands, generated and not hand-written.
- [tentative · agent] The crate version follows semver on its own line, independent of the `ocx` version. Each release records the `ocx-sdkgen` digest it was generated with and the minimum `ocx` it accepts. The crate stays at 0.x until the generator change above has landed.
- [tentative · agent] The provision surface is named `bootstrap` in every SDK (`bootstrap::ensure`, as the Python SDK's `bootstrap.ensure`), and the shared concepts keep one name across languages: discover, session config, retry policy.

## Assumptions

- [tentative · recon] The Rust SDK wraps the `ocx` binary as a subprocess. `ocx-sdkgen` emits the whole crate: 9 files, about 20,000 lines, marked "do not edit": types, 76 command argument structs with one function per command, exit and error tables, the environment manifest, contract versions, discovery (`OCX_BINARY_PIN`, then PATH), spawn, the version handshake and error mapping. It emits no retry, no bootstrap, no async and no fluent builder. See `.agents/research/research_sdkgen_and_contract.md`.
- [tentative · recon] This repository is work package X4 (contract C-038) of `../ocx/.claude/artifacts/plan_ocx_interface_contract.md`: regenerate with the pinned `ocx-sdkgen` (by digest, under a trust policy), run the conformance corpus and an integration suite, publish to crates.io by trusted publishing. X4 is marked "blocked: grant". `ocx-mirror` is the first consumer (X5).
- [tentative · recon] Principle N2 of `../ocx/.claude/artifacts/adr_ocx_interface_contract.md` allows an SDK no third-party runtime dependency beyond documented exceptions; for Rust those are serde and serde_json. Rust has no standard-library HTTP, TLS, SHA-256 or archive support, so a native provision module needs a further exception.
- [tentative · recon] `www-setup` has no frozen, patches or offline input. Its inputs cover binary acquisition only: `OCX_INSTALL_VERSION`, `OCX_INSTALL_DIST_URL`, `OCX_INSTALL_MIRROR_URL`, `OCX_INSTALL_CA_BUNDLE`, `OCX_INSTALL_FORCE`, `OCX_INSTALL_NO_SETUP` and a few more, plus four embedded placeholders. Managed config, frozen, patches, offline and registry mirrors are settings of `ocx` itself. See `.agents/research/research_bootstrap_surface.md`.
- [tentative · recon] The Python SDK is hand-written throughout; `ocx-sdkgen` has no Python backend. Its provision API (`bootstrap.ensure`) covers the installer grammar. Against the binary it lacks a field for the patch snapshot and for patches, accepts no inline PEM, does not hand the CA bundle to the child, and reads `OCX_SDK_EXE` where the generated Rust reads `OCX_BINARY_PIN`. Its exit-code table still lists the retired codes 82 to 86. See `.agents/research/research_python_sdk_inventory.md`.
- [tentative · recon] The error document carries `error.retryable`, true exactly when the kind is `temp_fail` (exit 75). No caller-side backoff schedule is specified anywhere. See `.agents/research/research_exit_codes_and_config_surface.md`.
- [tentative · recon] No SDK-family rule or bundle exists in `../grimoire-lore`, `../conventions` or `../ocx`. The Python SDK keeps its invariants in its own `agent-config/architecture.md`. `ocx-sdk-rust` has no entry in `../conventions/fleet.toml`. See `.agents/research/research_governance_and_stack.md`.
- [tentative · recon] The language-neutral corpus in `../ocx/crates/ocx_schema/contract/conformance/` covers decoding and the spawn environment only. Argument building, the handshake, output limits, cancellation, retry and provision have no language-neutral cases.
- [tentative · recon] In the generated Rust golden (`../ocx/crates/ocx_sdkgen/tests/golden/rust/`), the 90 enums in `types.rs` and the `Error` enum carry `#[non_exhaustive]`. The 190 structs in `types.rs` and the 77 argument structs in `commands.rs` have all-public fields and do not. The ADR's break table lists a new output field and a new optional flag as additive, with no ledger entry and no version bump.
- [tentative · agent] `ocx-mirror-sdk` is not a family member: it is a Python SDK for mirror generator scripts, not for the `ocx` CLI.

## Threads

- closed: how much of the Rust SDK is generated. All of the wire and process layer; see Assumptions.
- closed: whether bootstrap parity with `www-setup` forces a copy of every `ocx` setting. It does not; see the two-surface position in Decisions.
- closed: scope of the coming plan. The Rust SDK and the family rules; see Decisions.
- closed: how the Rust provision module obtains HTTP, TLS, SHA-256 and archive support under principle N2. An off-by-default cargo feature; see Decisions.
- closed: where the family rules live. A `../grimoire-lore` bundle; see Decisions.
- closed: the draft rule. The owner said it would work and left the design to the agent; clause 11 on stability was added after that. The clauses stay tentative until the restate.
- closed: clause 10 moves the owner's example of hand-written builders or traits for specific commands to the generator. The hand-written Rust layer holds bootstrap, a typed session config and retry. The owner did not object.
- open: whether the generator change for additive-safe Rust rides in this plan as a step in `../ocx` or is filed there first; it must land before the first publish either way.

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

- [NEEDS CLARIFICATION: Which further SDK languages are expected within about a year?]
  Recommended: plan for Python next and write the rules language-neutral — the ADR names only Rust and, later, Java; the Python SDK's notes mention Go.
- [NEEDS CLARIFICATION: Which variable names an explicit binary, `OCX_BINARY_PIN` (generated Rust) or `OCX_SDK_EXE` (Python)?]
  Recommended: one family name, decided in the plan — `ocx` sets `OCX_BINARY_PIN` on every spawn, so an SDK started inside `ocx` inherits it.
- [NEEDS CLARIFICATION: Is sha256 from the manifest enough for provision, or does the family require a signature check on the binary?]
  Recommended: sha256 now, with a pinned `dist/<sha256>.json` snapshot supported — no installer verifies a signature, so a stricter bar is a family-wide follow-up.
- [NEEDS CLARIFICATION: Where do the retry defaults (attempts, backoff, cap) and the list of mutating commands live as data?]
  Recommended: defaults in the family rule, taken from the Python SDK (3 attempts, 1 s base, factor 2, 30 s cap, full jitter); a per-command marker in `cli.json` as an upstream follow-up.
- [NEEDS CLARIFICATION: Who owns language-neutral cases for argument building, the handshake, limits and cancellation?]
  Recommended: `ocx`, added when a second generated SDK exists — until then the Rust-only tests in `ocx_sdkgen` cover them.
- [NEEDS CLARIFICATION: The contract baseline (v0.6.8) is behind HEAD (no `retryable`, 525 of 586 detail slugs). Which `ocx-sdkgen` release does this repository pin first?]
  Recommended: the first release that carries `error.retryable` — the retry layer depends on it.
