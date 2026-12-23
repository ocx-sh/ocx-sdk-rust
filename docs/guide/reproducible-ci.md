<!-- doc_type: how-to -->
<!-- doc_tier: everyday -->

# Reproduce a toolchain in CI

Pin the `ocx` binary and fail the job when the lock drifts.
You end with a check that runs the same `ocx` on every machine.
It exits non-zero when `ocx.lock` no longer matches `ocx.toml`.

## Pin the binary {#pin}

Pin `ocx` itself first, because every later result depends on it.
Three settings do that, from loosest to strictest:

- `OCX_BINARY_PIN` names the binary by path.
  `Ocx::discover` and `bootstrap::discover` read it before `PATH`.
  A rejected pin is final, and nothing else is tried.
- `Options::with_version` names an exact `ocx` version.
  Discovery accepts only a binary that reports that version.
- `Options::with_min_version` sets a floor for the version.

`bootstrap::ensure` downloads by version.
The manifest names the release tag, such as `v0.7.0`, and the archive's sha256.
For a manifest that cannot change, use a digest-pinned snapshot URL.
[Provide an ocx binary](bootstrap.md#snapshot) explains it.

The crate also refuses a binary whose contract does not match.
A runner with a different `ocx` therefore fails at the first call instead of
returning a different result.

## Fail on lock drift {#lock}

`ocx lock --check` verifies that `ocx.lock` is current relative to `ocx.toml`.
`Ocx::lock` runs it, and a failure comes back as `Error::Ocx`.
The `lock_missing` and `lock_stale` details mark the two cases.

```rust-run
// doc: ci_lock
use std::path::Path;

use ocx_sdk::bootstrap::{self, Options};
use ocx_sdk::{GlobalOptions, LockArgs};

/// Fails unless the pinned `ocx` finds `ocx.lock` current in `project`.
fn check_lock(project: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let options = Options::new().with_version(bootstrap::TESTED_OCX);
    let globals = GlobalOptions::new()
        .with_project(project)
        .with_frozen(true)
        .with_offline(true);
    let ocx = bootstrap::discover(&options)?.into_ocx().with_globals(globals);
    ocx.lock(&LockArgs::new().with_check(true))?;
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    check_lock(Path::new("."))?;
    println!("ocx.lock is current");
    Ok(())
}
```

<!-- output: ci_lock -->
```text
ocx.lock is current
```

The function needs the `bootstrap` feature.
It takes the project directory, finds exactly `bootstrap::TESTED_OCX`, and
returns an error when the lock is missing or stale.
`main` returns that error, so the program exits with 1 and the job fails.

`with_frozen(true)` keeps tag resolution on the local index.
`with_offline(true)` stops all network access.
Together they make the check a pure comparison of two files.

## Pair it with a session {#session}

Put the same variables on every call with a `Session`, so a job cannot
drift between steps.
[Configure a session](session-config.md#names) shows how.

## See also

- [Provide an ocx binary](bootstrap.md): pin and download `ocx`.
- [Configure a session](session-config.md): offline and frozen variables.
- [Handle errors and retry](errors-and-retry.md): branch on `lock_stale`.
