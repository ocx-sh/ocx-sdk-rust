<!-- doc_type: troubleshooting -->

# Fix a download that finds no release

Use this page when the manifest has no usable release for this machine.
The messages come from `bootstrap::Error`, which needs the `bootstrap` feature.
Each entry starts with the message as the crate prints it.

## Error: the manifest at {#manifest}

<!-- error: bootstrap::Error::Manifest -->

The message reads:

```text
the manifest at `<url>` is not usable: <reason>; check the dist URL
(`with_dist_url`)
```

It comes from `bootstrap::Error::Manifest`.

This issue occurs when the document at the dist URL is not the manifest the
installer reads.

Check the dist URL.

## Error: the manifest has no release {#no-release}

<!-- error: bootstrap::Error::NoRelease -->

The message reads:

```text
the manifest has no release `<version>` for `<target>`; name another version
(`with_version`) or a channel (`with_channel`)
```

It comes from `bootstrap::Error::NoRelease`.

This issue occurs when the manifest has no row for the version and the platform.

Name another version with `with_version` or a channel with `with_channel`.

## Error: no ocx release exists for {#unsupported-platform}

<!-- error: bootstrap::Error::UnsupportedPlatform -->

The message reads:

```text
no ocx release exists for <os> on <arch>; install ocx yourself and set
OCX_BINARY_PIN to it
```

It comes from `bootstrap::Error::UnsupportedPlatform`.

This issue occurs when this crate knows no release archive for the operating
system and architecture.

Install `ocx` by other means, and set `OCX_BINARY_PIN`.
