<!-- doc_type: landing -->
<!-- doc_tier: first-steps -->

# ocx-sdk for Rust

Use `ocx-sdk` to run `ocx` from Rust with typed arguments, decoded reports,
error values, retry and an optional download of `ocx` itself.

## Install {#install}

The crate starts the `ocx` binary as a child process, so a call behaves like
the same command in a shell.
It needs at least Rust 1.88 and an installed `ocx` 0.7.0 or later.
It was tested against `ocx` 0.7.0.

```sh
cargo add ocx-sdk
```

## Where to go next

### Start

- [Run your first pinned tool](guide/quickstart.md): the first working call,
  step by step.
- [Provide an ocx binary](guide/bootstrap.md): adopt an installed `ocx` or
  download one.

### Call ocx

- [Run a tool](guide/run-a-tool.md): output, exit codes and the environment.
- [Pass command arguments](guide/arguments.md): how setters map to flags.
- [Manage a project](guide/projects.md): add, lock and download its tools.
- [Publish a package](guide/publish.md): log in, bundle and push.

### Make it robust

- [Configure a session](guide/session-config.md): offline and frozen mode and
  registry credentials.
- [Handle errors and retry](guide/errors-and-retry.md): branch on failures and
  retry safe commands.
- [Reproduce a toolchain in CI](guide/reproducible-ci.md): pin `ocx` and fail
  when `ocx.lock` drifts from `ocx.toml`.

### Look something up

- [Find an error message](guide/troubleshooting.md): fixes for each message the
  crate prints.
- [Upgrade from 0.1](guide/upgrade.md): what to change in your code.
- [How the crate is layered](concepts/layers.md): why the crate wraps the CLI.
- [API reference](reference/api.md): features, environment variables and the
  generated API.
