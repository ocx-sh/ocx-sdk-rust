<!-- doc_type: troubleshooting -->

# Fix a download that cannot connect

Use this page when `bootstrap` cannot reach the dist server or the mirror.
The messages come from `bootstrap::Error`, which needs the `bootstrap` feature.
Each entry starts with the message as the crate prints it.

## Error: cannot reach {#network}

<!-- error: bootstrap::Error::Network -->

The message reads:

```text
cannot reach `<url>`: <cause>; check the network, the HTTPS_PROXY and NO_PROXY
variables and the CA bundle (`with_ca_bundle`)
```

It comes from `bootstrap::Error::Network`.

This issue occurs when the download client cannot connect or finish the
transfer.
Common causes are a missing proxy setting, a wrong proxy bypass or a
corporate CA that the default trust store lacks.

A transfer also ends when it passes a deadline.
The limits are 30 seconds to connect, 30 seconds to the response headers and
30 seconds without progress between two reads.
The whole call, redirects and body included, may take 15 minutes.
The deadlines are fixed in the crate.

Set `HTTPS_PROXY` and `NO_PROXY` as needed.
Hand the CA to bootstrap with `Options::with_ca_bundle` or
`OCX_INSTALL_CA_BUNDLE`.
On a slow link, download the archive by other means and set `OCX_BINARY_PIN`.
See the [proxy variables](../../reference/api.md#proxy).
Without network, `bootstrap::discover` still works, because it opens no
connection.

## Error: is not a usable proxy {#proxy}

<!-- error: bootstrap::Error::Proxy -->

The message reads:

```text
<variable> is not a usable proxy: <reason>; fix or unset <variable>
```

It comes from `bootstrap::Error::Proxy`.

This issue occurs when a proxy variable holds an unusable value, for example
a `socks5` URL.

Fix or unset the named variable.

## Error: the CA bundle cannot be used {#ca-bundle}

<!-- error: bootstrap::Error::CaBundle -->

The message reads:

```text
the CA bundle `<path>` cannot be used: <reason>; fix the file named by
`with_ca_bundle` or OCX_INSTALL_CA_BUNDLE
```

It comes from `bootstrap::Error::CaBundle`.

This issue occurs when the file named by `Options::with_ca_bundle` or
`OCX_INSTALL_CA_BUNDLE` cannot be read or holds no certificate.

Point the option or the variable at a PEM file with the CA certificates.

## Error: answered with HTTP status {#http-status}

<!-- error: bootstrap::Error::Http -->

The message reads:

```text
`<url>` answered with HTTP status <status>; check the URL (`with_dist_url` or
`with_mirror_url`)
```

It comes from `bootstrap::Error::Http`.

This issue occurs when the dist server or the mirror returned an error status.
The usual cause is a wrong URL.

Check `with_dist_url` and `with_mirror_url`.
