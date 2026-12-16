<!-- doc_type: readme -->

# ocx-sdk

A typed Rust client for the `ocx` CLI.
It runs `ocx` as a child process and returns typed reports.

It needs at least Rust 1.88 and an installed `ocx`.
It was tested against `ocx` 0.7.0.

## Usage

The crate is not on crates.io yet. Depend on it from git:

```sh
cargo add --git https://github.com/ocx-sh/ocx-sdk-rust ocx-sdk
```

At the first release, `cargo add ocx-sdk` replaces the git form.

Read the
[quickstart](https://ocx.sh/integrations/rust/guide/quickstart/) to make a
first call.

## License

Licensed under
[Apache-2.0](https://github.com/ocx-sh/ocx-sdk-rust/blob/main/LICENSE).
