<!-- doc_type: changelog -->

# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.2.0] - 2026-12-24

### Added

- One setter per flag pair replaces its with_no_* setter, and choice flags take an enum instead of a string **BREAKING**

### Documentation

- Every example is a tested program, and five new guides cover running tools, arguments, projects, publishing and the upgrade from 0.1

### Fixed

- Concurrent forced installs no longer fail, and leave no folder in the cache on Windows *(bootstrap)*

## [0.1.1] - 2026-12-17

### Added

- `Ocx::without_env` removes an inherited variable, such as a credential, from the environment of every child *(sdk)*
- `Ocx::with_stderr_handler` hands over what a command wrote to stderr, also when it succeeded *(sdk)*

## [0.1.0] - 2026-12-16

### Added

- Typed client for the `ocx` command-line tool: one method on `Ocx` per command, argument structs and report types *(sdk)*
- Generated command layer built by the published `ghcr.io/ocx-sh/ocx/sdkgen` package, for `ocx` 0.7.0 or later and tested against 0.7.0, with Rust 1.88 as the minimum *(sdkgen)*
- `session` module: a `Session` of environment pairs for the `ocx` child, with redaction of secret values in `Debug`, in the session and in the `Ocx` it is applied to; a secret the child prints on stderr is not scrubbed from `Error::Exited` *(session)*
- `retry` module: `RetryPolicy` and `retry::run`, which retry only failures that `ocx` marks as retryable *(retry)*
- `bootstrap` feature: `bootstrap::discover` and `bootstrap::ensure` find an `ocx` binary or download and verify one *(bootstrap)*
- Documentation site with a quickstart, how-to guides, a reference, a concepts page and troubleshooting pages *(docs)*

[0.2.0]: https://github.com/ocx-sh/ocx-sdk-rust/compare/v0.1.1..v0.2.0
[0.1.1]: https://github.com/ocx-sh/ocx-sdk-rust/compare/v0.1.0..v0.1.1
[0.1.0]: https://github.com/ocx-sh/ocx-sdk-rust/tree/v0.1.0
