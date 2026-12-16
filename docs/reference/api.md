<!-- doc_type: reference -->

# API reference {#api}

This page describes the crate's feature flags, the environment variables it
reads, the support policy and the route for testing code that uses it.
The item-level API is generated from the source and lives on docs.rs.

## Item-level API {#items}

The item-level API is at [docs.rs/ocx-sdk](https://docs.rs/ocx-sdk).
The crate is not published yet, so that link is valid from the first release.
Until then, build the same pages from a checkout:

```sh
cargo doc --open --all-features
```

Every item of the generated layer has one public path.
`Ocx`, `Error`, `Outcome`, `Limits`, `CancelToken` and the argument structs sit
at the crate root, as in `ocx_sdk::Ocx` and `ocx_sdk::LoginArgs`.
The report types, the environment names and the contract tables sit in the
modules `types`, `env` and `contract`, and are not repeated at the root.
Three modules are hand-written: `session`, `retry` and `bootstrap`.
The hand-written types are not re-exported at the root, so callers write
`ocx_sdk::session::Session`.

## Crate facts {#facts}

- Crate name: `ocx-sdk` (`Cargo.toml` `[package]`)
- Minimum Rust version: 1.88 (`rust-version`)
- License: Apache-2.0 (`license`)
- Minimum `ocx`: 0.7.0, a record in `[package.metadata.ocx-sdk]`
  `minimum-ocx`. It is the support floor this crate is tested against.
- Oldest contract release: 0.6.4, the constant `contract::MINIMUM_OCX`. It is
  the oldest `ocx` that publishes the contract at all, and the number the
  `Unsupported` error prints. A binary between 0.6.4 and 0.7.0 passes that
  first check, and the handshake then judges it command by command by the
  contract map. Use 0.7.0 or later.
- Tested `ocx`: 0.7.0 (`[package.metadata.ocx-sdk]` `tested-ocx`)

The default build has two runtime dependencies: `serde` and `serde_json`.

## Feature flags {#features}

### `bootstrap` {#feature-bootstrap}

Adds the `bootstrap` module, which finds an `ocx` binary or downloads and
verifies one.
Off by default.

```toml
[dependencies]
ocx-sdk = { version = "0.1", features = ["bootstrap"] }
```

- Default: off
- Enables: `ureq` (rustls), `sha2`, `flate2`, `zip`, and `tar` on Linux and
  macOS
- Build requirement: A C compiler, because rustls uses `aws-lc-rs`
- Guide: [Provide an ocx binary](../guide/bootstrap.md#discover)

docs.rs builds the crate with all features, so the `bootstrap` items appear
there.

## Environment variables {#variables}

### Variables the crate reads {#read}

Variables that locate the `ocx` binary, shape its download or place the cache:

- `OCX_BINARY_PIN`: Names the binary to use. A pin is final. Read by
  `bootstrap::discover`.
- `PATH`, `Path`: Where `ocx` is looked up. `Path` is the Windows spelling. Read
  by `bootstrap::discover`.
- `OCX_INSTALL_VERSION`: The exact version to install. `Options::with_version`
  takes precedence. Read by `bootstrap`.
- `OCX_INSTALL_DIST_URL`: The manifest URL. It must use `https`. Read by
  `bootstrap::ensure`.
- `OCX_INSTALL_MIRROR_URL`: Archives come from `<mirror>/<tag>/<filename>`. Read
  by `bootstrap::ensure`.
- `OCX_INSTALL_CA_BUNDLE`: Replaces the trust store for bootstrap downloads.
  Read by `bootstrap::ensure`.
- `OCX_INSTALL_FORCE`: Installs a fresh binary even when an acceptable one
  exists. Read by `bootstrap::ensure`.
- `OCX_EXTRA_CA_CERTS`: Set on the child when a CA bundle is configured, unless
  the environment already names one. Read by `bootstrap::ensure`.
- `XDG_CACHE_HOME`, `HOME`: Locate the cache root on Linux. `HOME` also does so
  on macOS. Read by `bootstrap`.
- `LOCALAPPDATA`: Locates the cache root on Windows. Read by `bootstrap`.

Every `OCX_INSTALL_*` variable has a setter on `bootstrap::Options`, and the
setter takes precedence.
An empty variable counts as unset.
`bootstrap::Options::with_environment` replaces the process environment with a
snapshot you supply.

### Proxy variables {#proxy}

The download client reads these variables from the same snapshot.
The lower-case spelling wins over the upper-case one, and `HTTPS_PROXY` wins
over `ALL_PROXY`.
Only `http` and `https` proxy URLs are supported.

- `HTTPS_PROXY`, `https_proxy`: The proxy for downloads.
- `ALL_PROXY`, `all_proxy`: The proxy when no `HTTPS_PROXY` variable is set.
- `NO_PROXY`, `no_proxy`: Hosts that bypass the proxy.

`HTTP_PROXY` is not read, because every request is made over `https`.
Any other proxy scheme, such as `socks5`, returns `bootstrap::Error::Proxy`.

### Variables read and ignored {#ignored}

The installer script `setup.ocx.sh` honours more variables than the crate.
The crate reads these and ignores them, because it has no matching behaviour:

- `OCX_INSTALL_QUIET`: Bootstrap prints nothing.
- `OCX_INSTALL_PRINT_PATH`: Bootstrap returns a `Found` value, not a printed
  path.
- `OCX_INSTALL_NO_SMOKETEST`: The smoke test always runs, because it decides
  whether an entry is usable.
- `OCX_INSTALL_DOWNLOADER`: There is no `curl` or `wget`, because `ureq` downloads.
- `OCX_INSTALL_REPO`: Download URLs come from the manifest.
- `OCX_INSTALL_NO_SETUP`, `OCX_NO_MODIFY_PATH`, `GITHUB_PATH`: Bootstrap never
  runs `ocx self setup` and edits no `PATH` or profile.

### Variables for the `ocx` child {#child}

The crate does not read the public `ocx` variables, such as `OCX_OFFLINE`,
`OCX_FROZEN`, `OCX_HOME` and `OCX_REMOTE`.
A `session::Session` sets them on the child process, which reads them.
`env::PUBLIC` lists every public variable with a summary.
See [Configure a session](../guide/session-config.md).

## Bootstrap cache {#cache}

Bootstrap installs below `<cache-root>/ocx-sdk/v1/<version>/<target>/`.
The directory holds the binary and a `source.json` record with the archive
digest, the binary digest and the URL.
`Options::with_cache_dir` replaces the cache root.

## Stability policy {#stability}

- `cargo semver-checks` runs on every pull request.
- A change in the generated contract that only adds items is released as a patch
  version while the crate is below 1.0.
- A breaking contract change is released as a minor version below 1.0 and as a
  major version afterwards.
- A deprecated API stays for at least one minor release before removal.
- Raising the minimum Rust version is a minor release and appears in the
  changelog.
- `Error`, `Outcome`, the argument structs, the report types and the
  `bootstrap` enums are `#[non_exhaustive]`, so a new variant or field is not a
  break.
- `Unknowns` and `contract::Decoded` are sealed: you call them and cannot
  implement them, so they may gain methods.

## Testing code that uses the crate {#testing}

Report types and the struct-like `Error` variants are `#[non_exhaustive]`.
Code outside the crate cannot build them with a struct literal.
Two routes remain:

- Deserialize a report from JSON with `serde_json`, and pass it to the code
  under test.
- Write a fake `ocx` executable that prints a fixed document, and pass its path
  to `Ocx::new`.

The crate's own tests use both routes, with committed documents captured from a
real `ocx` as the corpus.
