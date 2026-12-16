<!-- doc_type: troubleshooting -->

# Fix a binary the crate cannot talk to

Use this page when `ocx` is too old, out of step with the crate or prints an
unexpected report.
Each entry starts with the message as the crate prints it.
The entry for a binary that cannot start is on [Fix a call that
fails](failed-call.md#spawn).

## Error: which predates the contract {#unsupported}

<!-- error: Error::Unsupported -->

The message reads:

```text
`ocx version` reports ocx <found>, which predates the contract that starts at
<minimum>; update ocx to <minimum> or later
```

It comes from `Error::Unsupported`.

This issue occurs when the binary reports a version below `<minimum>`, the
oldest `ocx` release that publishes the machine contract at all.
That number is `contract::MINIMUM_OCX`, 0.6.4.
It is below the release this crate is tested against, which is 0.7.0 and
is the `minimum-ocx` of the [API reference](../../reference/api.md#facts).
A binary between the two passes this first check, and the contract map then
judges it command by command.

Use `ocx` 0.7.0 or later.

## Error: is at contract version {#contract-mismatch}

<!-- error: Error::ContractMismatch -->

The message reads:

```text
<subject> is at contract version <found>, this SDK expects <expected>; update
ocx or the SDK so the two agree
```

It comes from `Error::ContractMismatch`.

This issue occurs when a report or the binary carries another contract version
than the one this crate was generated from.
The binary and the crate are out of step.

Install the `ocx` release the crate was tested with, listed in the [API
reference](../../reference/api.md#facts).
Or update the crate.

## Error: cannot be used: install an ocx release this SDK supports {#incompatible}

<!-- error: bootstrap::Error::Incompatible -->

The message reads:

```text
`<path>` cannot be used: <reason>; install an ocx release this SDK supports
```

It comes from `bootstrap::Error::Incompatible`, which needs the `bootstrap`
feature.

This issue occurs when `bootstrap` found a binary at `<path>` but its handshake
failed or its contract differs from the one this crate speaks.
The reason names which.

Install an `ocx` release the crate supports, or call `bootstrap::ensure` to
download one.

## Error: ocx printed output the contract does not describe {#decode}

<!-- error: Error::Decode -->

The message reads:

```text
ocx printed output the contract does not describe: <error>; update ocx or the
SDK
```

It comes from `Error::Decode`.

This issue occurs when standard output is not the report the command promises.
A wrong binary, a wrapper script that prints extra text or an `ocx` release with
another output format can cause it.

Run the same command in a shell with `--format json` and compare.
Pin the binary the crate was tested with.
