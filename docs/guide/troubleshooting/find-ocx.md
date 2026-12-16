<!-- doc_type: troubleshooting -->

# Fix a missing or rejected binary

Use this page when `ocx` is not found, or when a binary is found and refused.
Some messages come from `bootstrap::Error`, which needs the `bootstrap` feature.
Each entry starts with the message as the crate prints it.

## Error: no ocx binary found in OCX_BINARY_PIN or on PATH {#binary-not-found}

<!-- error: Error::BinaryNotFound -->

The message reads:

```text
no ocx binary found in OCX_BINARY_PIN or on PATH; set OCX_BINARY_PIN to the
binary or put ocx on PATH
```

It comes from `Error::BinaryNotFound`.

This issue occurs when `Ocx::discover` finds no `ocx` on `PATH` and no pin names
one.
`Ocx::discover` never downloads a binary.

Install `ocx`, or set `OCX_BINARY_PIN` to a binary.
With the `bootstrap` feature, call `bootstrap::ensure` to download one.
See [Provide an ocx binary](../bootstrap.md#discover).

## Error: no ocx binary was found through OCX_BINARY_PIN {#bootstrap-not-found}

<!-- error: bootstrap::Error::NotFound -->

The message reads:

```text
no ocx binary was found through OCX_BINARY_PIN, PATH or the bootstrap cache;
install ocx, or call `bootstrap::ensure` to download one
```

It comes from `bootstrap::Error::NotFound` with an empty `rejected` list.

This issue occurs when `bootstrap::discover` finds no candidate in the pin, on
`PATH` or in the cache.

Install `ocx`, or call `bootstrap::ensure`, which downloads and verifies a
binary.

## Error: no usable ocx binary was found; rejected: {#rejected}

<!-- error: bootstrap::Error::NotFound -->

The message reads:

```text
no usable ocx binary was found; rejected: `<path>`: <reason>; `<path>`:
<reason>; install a fitting ocx, or call `bootstrap::ensure` to download one
```

It comes from `bootstrap::Error::NotFound` with a list of rejected candidates.

This issue occurs when `bootstrap` found `ocx` binaries but none is acceptable.
A binary is rejected when its version is not a plain release, differs from
`with_version` or is below `with_min_version`.
It is also rejected when its contract does not match the one this crate was
generated from.

Read the reason next to each path.
Install an `ocx` release the crate supports, which is 0.7.0 or later, or call
`bootstrap::ensure`.
See [What makes a binary acceptable](../bootstrap.md#acceptable).

## Error: OCX_BINARY_PIN names a binary that cannot be used {#pin-rejected}

<!-- error: bootstrap::Error::PinRejected -->

The message reads:

```text
OCX_BINARY_PIN names `<path>`, which cannot be used: <reason>; fix the path or
unset OCX_BINARY_PIN
```

It comes from `bootstrap::Error::PinRejected`.

This issue occurs when `OCX_BINARY_PIN` is set and the named file is missing,
not runnable or not acceptable.
A pin is final, so no other place is tried.
A pin that ends in `.bat` or `.cmd` is also rejected.

Fix the path, or unset the variable.
