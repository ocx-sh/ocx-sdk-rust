# Docs inventory: ocx-sdk (Rust)

Written: 2026-12-15 · Source: `discover_docs_and_lore.md` A4, the ADR, the crate surface in this repository.

**Product shape:** library.
**Docs source:** `docs/`; the site in `site/` renders it under `/integrations/rust/`.
**Scope:** published pages only: `docs/**` and the root `README.md`. Agent config and the vendored conformance corpus carry no declaration and sit outside the docs gate.

## Candidate tasks

Every entry point of the crate appears either here or in the out-of-scope list.

| # | Task | User need | Tier | Source | Page |
|---|---|---|---|---|---|
| 1 | Add the crate and run one command | "Show me it works before I read anything else" | first-steps | `Ocx::new`, `Ocx::about`, README install line | `guide/quickstart.md` |
| 2 | Provide an `ocx` binary: adopt or download | "My machine has no `ocx`" | everyday | `bootstrap::discover`, `bootstrap::ensure` | `guide/bootstrap.md` |
| 3 | Configure offline, frozen, mirrors, auth | "My job must not touch the network" | everyday | `session::Session`, generated `env` names | `guide/session-config.md` |
| 4 | Branch on errors, retry what is retryable | "A pull failed once; retry it safely" | everyday | `retry::run`, `RetryPolicy`, generated `Error` | `guide/errors-and-retry.md` |
| 5 | Pin `ocx` and fail on lock drift in CI | "The same toolchain on every runner" | integration | `OCX_BINARY_PIN`, `bootstrap::TESTED_OCX`, `ocx.lock` | `guide/reproducible-ci.md` |
| 6 | Look up a type, method or feature flag | "What does this take?" | none (reference) | generated surface, features, `OCX_INSTALL_*` | `reference/api.md` |
| 7 | Understand why the crate wraps the CLI | "Why not call a library?" | none (explanation) | ADR D1, family clause 1 and 2 | `concepts/layers.md` |
| 8 | Fix a failure | "It says `ContractMismatch`" | none (troubleshooting) | `Error` variants, `bootstrap::Error` | `guide/troubleshooting.md` |

Out of scope, named so the longlist stays auditable: an async guide (no async API), a contributing group (linked to GitHub), a changelog page (`CHANGELOG.md` is the source), per-command pages (the generated API reference on docs.rs).

## Page inventory

| Path | Title | `doc_type` | `doc_tier` | Purpose |
|---|---|---|---|---|
| `docs/index.md` | ocx-sdk for Rust | landing | first-steps | What the crate is, the install command, links to the quickstart and the guides |
| `docs/guide/quickstart.md` | Run your first pinned tool | tutorial | first-steps | One linear path: `cargo add`, adopt a binary, run one command |
| `docs/guide/bootstrap.md` | Provide an ocx binary | how-to | everyday | Adopt or download and verify; pin, mirror, CA bundle, checksum |
| `docs/guide/session-config.md` | Configure a session | how-to | everyday | Pass-through settings as environment |
| `docs/guide/errors-and-retry.md` | Handle errors and retry | how-to | everyday | Exit code and detail, retryable only, never a mutating command by default |
| `docs/guide/reproducible-ci.md` | Reproduce a toolchain in CI | how-to | integration | Pin by tag, pull the lock, fail on drift |
| `docs/reference/api.md` | API reference | reference | none | Pointer to docs.rs, feature table, environment variables |
| `docs/concepts/layers.md` | How the crate is layered | explanation | none | Generated layer versus hand-written layers, version refusal |
| `docs/guide/troubleshooting.md` | Troubleshooting | troubleshooting | none | One entry per error a reader meets |
| `README.md` | ocx-sdk | readme | none | Install line, link to the site |

Sidebar groups: Home (index); Start (quickstart, bootstrap); Guides (session-config, errors-and-retry, reproducible-ci, troubleshooting); Concepts (layers); Reference (api).

## Coverage

| Entry point or surface | Task | Page | Action |
|---|---|---|---|
| `Ocx::new`, `Ocx::discover`, generated commands | 1 | quickstart | write |
| `bootstrap::{discover, ensure, Options, Found}` | 2 | bootstrap | write |
| `session::Session`, `env` constants | 3 | session-config | write |
| `retry::{run, RetryPolicy, is_retryable}`, `Error` | 4 | errors-and-retry | write |
| `OCX_BINARY_PIN`, `OCX_INSTALL_*`, proxy variables | 5, 6 | reproducible-ci, api | write |
| Feature `bootstrap` | 2, 6 | bootstrap, api | write |
| `Limits`, `CancelToken` | 4 | errors-and-retry | write |
| Generated `*Args`, report types | 6 | api (links to docs.rs) | link |
| Process-tree kill, timeout | 4 | errors-and-retry | write after the generator batch |

## Delete list

Empty. No page exists yet.
