<!-- doc_type: tutorial -->
<!-- doc_tier: first-steps -->

# Run your first pinned tool

Run one version of a tool from Rust, on a machine that does not have the tool.
You end with a program that downloads ShellCheck 0.11.0 and prints its version.

You need at least Rust 1.88 and `ocx` 0.7.0 or later on your `PATH`.
The crate was tested against `ocx` 0.7.0.

## Create a project

Create a binary crate and add the SDK to it:

```sh
cargo new first-call
cd first-call
cargo add ocx-sdk
```

## Write the call

Replace `src/main.rs` with this program:

```rust-run
// doc: quickstart
use ocx_sdk::{Error, Ocx, PackageExecArgs};

fn main() -> Result<(), Error> {
    let ocx = Ocx::discover()?;
    let run = ocx.package_exec(&PackageExecArgs::new(
        ["ocx.sh/shellcheck/shellcheck:0.11.0"],
        ["shellcheck", "--version"],
    ))?;
    print!("{}", String::from_utf8_lossy(&run.stdout));
    Ok(())
}
```

`Ocx::discover` finds the `ocx` binary.
It reads `OCX_BINARY_PIN` first, then searches `PATH`.
`package_exec` runs `ocx package exec`.
It takes the packages to put on `PATH` and the command to run.

## Run it

```sh
cargo run
```

`ocx` downloads the package on the first run, and the program prints:

<!-- output: quickstart -->
```text
ShellCheck - shell script analysis tool
version: 0.11.0
license: GNU General Public License, version 3
website: https://www.shellcheck.net
```

Run it again, and the package comes from the local store.

## Next steps

You ran a pinned tool without installing it.
To run your own packages and read the exit code, follow
[Run a tool](run-a-tool.md).
To download `ocx` when none is installed, follow
[Provide an ocx binary](bootstrap.md).
