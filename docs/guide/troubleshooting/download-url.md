<!-- doc_type: troubleshooting -->

# Fix a download URL that is refused

Use this page when `bootstrap` refuses the dist or mirror URL before it opens a
connection.
The messages come from `bootstrap::Error`, which needs the `bootstrap` feature.
Each entry starts with the message as the crate prints it.

## Error: is not an https URL {#not-https}

<!-- error: bootstrap::Error::NotHttps -->

The message reads:

```text
`<url>` is not an https URL; bootstrap downloads over https only, so use an
https URL
```

It comes from `bootstrap::Error::NotHttps`.

This issue occurs when `OCX_INSTALL_DIST_URL`, `with_dist_url`,
`OCX_INSTALL_MIRROR_URL` or `with_mirror_url` names a URL without `https`.

Use an `https` URL.

## Error: carries a user name or password {#url-credentials}

<!-- error: bootstrap::Error::UrlCredentials -->

The message reads:

```text
`<url>` carries a user name or password; bootstrap does not send credentials in
a URL, so remove them from the URL
```

It comes from `bootstrap::Error::UrlCredentials`.
The URL in the message has the credentials removed.

This issue occurs when a dist or mirror URL has the form
`https://user:password@host/`.

Remove the user name and the password from the URL.
