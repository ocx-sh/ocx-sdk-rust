<!-- doc_type: landing -->
<!-- doc_tier: first-steps -->

# ocx-sdk for Rust

Use `ocx-sdk` to run `ocx` from Rust with typed arguments, decoded reports,
error values, retry and an optional download of `ocx` itself.

## Install {#install}

The crate starts the `ocx` binary as a child process, so a call behaves like
the same command in a shell.
It needs at least Rust 1.88 and an installed `ocx`, and it was tested against
`ocx` 0.7.0.

The crate is not on crates.io yet. Add it from git:

```sh
cargo add --git https://github.com/ocx-sh/ocx-sdk-rust ocx-sdk
```

From the first release, `cargo add ocx-sdk` works.

## Where to go next

- [Run your first pinned tool](guide/quickstart.md): the first working call,
  step by step.
- [Provide an ocx binary](guide/bootstrap.md): adopt an installed `ocx` or
  download one.
- [Configure a session](guide/session-config.md): offline and frozen mode and
  registry credentials.
- [Handle errors and retry](guide/errors-and-retry.md): branch on failures and
  retry safe commands.
- [Reproduce a toolchain in CI](guide/reproducible-ci.md): pin `ocx` and fail
  when `ocx.lock` drifts from `ocx.toml`.
- [Find an error message](guide/troubleshooting.md): fixes for each message the
  crate prints.
- [How the crate is layered](concepts/layers.md): why the crate wraps the CLI.
- [API reference](reference/api.md): features, environment variables and the
  generated API.
