<!-- doc_type: tutorial -->
<!-- doc_tier: first-steps -->

# Run your first pinned tool

Adopt an installed `ocx` binary and run one command from Rust.
You end with a program that prints the version of your `ocx`.

You need at least Rust 1.88 and `ocx` on your `PATH`.
The crate was tested against `ocx` 0.7.0.

## Create a project

Create a binary crate and add the SDK to it.
The crate is not on crates.io yet, so depend on it from git:

```sh
cargo new first-call
cd first-call
cargo add --git https://github.com/ocx-sh/ocx-sdk-rust ocx-sdk
```

From the first release, `cargo add ocx-sdk` replaces the last line.

## Write the call

Replace `src/main.rs` with this program:

```rust-run
// doc: quickstart
use ocx_sdk::{Error, Ocx};

fn main() -> Result<(), Error> {
    let ocx = Ocx::discover()?;
    let about = ocx.about()?;
    println!("ocx {}", about.version);
    Ok(())
}
```

`Ocx::discover` finds the binary.
It reads `OCX_BINARY_PIN` first, then searches `PATH`.
`about` runs `ocx about` and returns its report as a typed value.

## Run it

```sh
cargo run
```

The program prints `ocx 0.7.0`, or the version of the `ocx` you installed.

## Next steps

You ran one typed command.
To download `ocx` when none is installed, follow
[Provide an ocx binary](bootstrap.md).
To handle a failed call, read
[Handle errors and retry](errors-and-retry.md).
