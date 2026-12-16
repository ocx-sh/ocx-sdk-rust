---
paths:
  - "**/Cargo.toml"
  - "**/*.rs"
  - "**/deny.toml"
  - "**/rust-toolchain.toml"
  - "taskfile.yml"
  - "taskfiles/**"
---

# Rust library deviations

House rules in `rust-cargo.md` and `rust-quality.md` assume shipped binaries.
This repo publishes a library, so it deviates from the rules below.
Every other rule applies unchanged. REL-06 (trusted publishing) is kept.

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

## What the published crate carries

The package ships `src/**`, which holds the `cfg(test)` sources (`conformance_tests.rs`, `bootstrap/tests_*.rs`, the `tests.rs` files), and no `tests/` directory.
`cargo package --locked --all-features` passes, because the verify build excludes `cfg(test)` code.
The test-only source files ship in the package on purpose, and `cargo test` on the unpacked crate is not supported.
A `cargo test --lib` on the unpacked crate does not pass: with default features it compiles and its conformance tests fail on the missing corpus under `tests/conformance`, and with `--features bootstrap` it does not compile, because `src/bootstrap/mod.rs` reads `../../tests/support`.
Run the tests from the repository.
