<!-- doc_type: troubleshooting -->

# Find an error message {#troubleshooting}

Fixes for errors the crate returns.
Find the message you got, then open the page that holds its entry.
Messages that end in a suggestion come from `bootstrap::Error`, which needs the
`bootstrap` feature.

- [Fix a missing or rejected binary](troubleshooting/find-ocx.md): no `ocx`
  found, or a pin that fails.
- [Fix a binary the crate cannot talk to](troubleshooting/binary-contract.md):
  an old `ocx`, a contract mismatch, an unusable binary or an unreadable
  report.
- [Fix a call that fails](troubleshooting/failed-call.md): `ocx` failed,
  exited with a status, got an invalid argument or could not start.
- [Fix a call that stops early](troubleshooting/stopped-call.md): an output
  limit, a timeout or a cancel.
- [Fix a download that cannot connect](troubleshooting/download-network.md):
  a network, proxy, CA bundle or HTTP status error.
- [Fix a download URL that is refused](troubleshooting/download-url.md): a URL
  without https or with a password.
- [Fix a download that finds no release](troubleshooting/download-release.md):
  an unusable manifest, or no release for this machine.
- [Fix a download that does not install](troubleshooting/download-install.md):
  a wrong digest, a download that is too large or a bad archive.
- [Fix a download that cannot be stored](troubleshooting/download-store.md): a
  bad cache directory or a file that cannot be accessed.
