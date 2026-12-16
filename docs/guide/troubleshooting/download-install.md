<!-- doc_type: troubleshooting -->

# Fix a download that does not install

Use this page when a download arrives and `bootstrap` refuses it.
The messages come from `bootstrap::Error`, which needs the `bootstrap` feature.
Each entry starts with the message as the crate prints it.

## Error: the download from {#checksum}

<!-- error: bootstrap::Error::ChecksumMismatch -->

The message reads:

```text
the download from `<url>` hashes to <found>, expected <expected>; nothing was
installed, so retry or check the mirror (`with_mirror_url`)
```

It comes from `bootstrap::Error::ChecksumMismatch`.

This issue occurs when the archive differs from the digest in the manifest.
A damaged transfer or a tampered mirror can cause it.
Nothing is written to the cache.

Retry first.
When the error repeats, check the mirror set with `with_mirror_url`.

## Error: is larger than the limit of {#too-large}

<!-- error: bootstrap::Error::TooLarge -->

The message reads:

```text
<what> is larger than the limit of <n> bytes and was not used; check that the
URL names an ocx release
```

It comes from `bootstrap::Error::TooLarge`.

This issue occurs when a download or an archive entry passes its size cap.
The URL probably does not name an `ocx` release.

Check the URL.

## Error: the release archive is not usable {#archive}

<!-- error: bootstrap::Error::Archive -->

The message reads:

```text
the release archive is not usable: <reason>: <io error>; check the download
source
```

The `<io error>` part is absent when no I/O error caused it.
It comes from `bootstrap::Error::Archive`.

This issue occurs when the archive does not hold exactly one `ocx` file.

Check the dist URL and the mirror content.

## Error: is neither .tar.gz nor .zip {#unsupported-archive}

<!-- error: bootstrap::Error::UnsupportedArchive -->

The message reads:

```text
the release archive `<filename>` is neither .tar.gz nor .zip; check the dist URL
(`with_dist_url`)
```

It comes from `bootstrap::Error::UnsupportedArchive`.

This issue occurs when the manifest names an archive of another format.

Check the dist URL.
