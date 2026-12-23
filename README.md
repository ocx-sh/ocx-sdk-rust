<!-- doc_type: readme -->

# ocx-sdk

A typed Rust client for the `ocx` CLI.
It runs `ocx` as a child process and returns typed reports.

It needs at least Rust 1.88 and an installed `ocx` 0.7.0 or later.
It was tested against `ocx` 0.7.0.

## Usage

```sh
cargo add ocx-sdk
```

This program runs ShellCheck 0.11.0 and prints its version.
`ocx` downloads the tool on the first run.

```rust,no_run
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

Read the
[quickstart](https://ocx.sh/integrations/rust/guide/quickstart/) for the steps,
and the [guides](https://ocx.sh/integrations/rust/) for projects, publishing,
errors and retry.
The programs in
[`examples/`](https://github.com/ocx-sh/ocx-sdk-rust/tree/main/examples) are
the ones the guides show.

## License

Licensed under
[Apache-2.0](https://github.com/ocx-sh/ocx-sdk-rust/blob/main/LICENSE).
