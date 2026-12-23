<!-- doc_type: how-to -->
<!-- doc_tier: everyday -->

# Provide an ocx binary

Adopt an `ocx` binary that is already installed, or download and verify one with
the `bootstrap` feature.
You end with a `Found` value that turns into an `Ocx` handle.

You need the `bootstrap` feature for both calls on this page:

```sh
cargo add ocx-sdk --features bootstrap
```

The feature pulls in `ureq` with `rustls`, and that pulls in `aws-lc-rs`.
Building `aws-lc-rs` needs a C compiler on your machine.
Without the feature the crate has no download code and no C dependency.

## Adopt an installed binary {#discover}

`bootstrap::discover` finds an acceptable `ocx` and never downloads one.
It opens no network connection.

```rust-run
// doc: bootstrap_discover
use ocx_sdk::bootstrap::{self, Options};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let found = bootstrap::discover(&Options::new())?;
    println!(
        "ocx {} from {:?} at {}",
        found.version(),
        found.source(),
        found.path().display()
    );
    let ocx = found.into_ocx();
    println!("{}", ocx.about()?.version);
    Ok(())
}
```

<!-- output: bootstrap_discover -->
```text
ocx 0.7.0 from Path at /usr/local/bin/ocx
0.7.0
```

`discover` tries three places in order:

1. The path in `OCX_BINARY_PIN`.
2. The first `ocx` on `PATH`.
3. The install in the bootstrap cache with the highest version.

A pin is final.
When the pinned binary is unusable, `discover` returns `Error::PinRejected` and
tries nothing else.
Otherwise it returns `Error::NotFound`, which lists every rejected candidate
with its reason.
`Found::source` reports which place won: `Pin`, `Path`, `Cache` or `Download`.

### What makes a binary acceptable {#acceptable}

`discover` runs the binary's version handshake and accepts it only when all of
these hold:

- The reported version is a plain `X.Y.Z` release.
- The version equals `with_version`, and is not below `with_min_version`, when
  you set them.
- The binary's contract matches the contract this crate was generated from.

A binary whose contract does not match is refused, even when its version looks
right.
It then shows up in `rejected` with the reason.
A binary below the supported version, such as `ocx` 0.6.8, ends here.

## Download a binary {#ensure}

`bootstrap::ensure` runs `discover` first and downloads only when it finds
nothing.
It downloads only when you call it, never as a side effect of `discover` or
`Ocx::discover`.

<!-- doc-norun: ensure downloads from the network, so a test would need it -->
```rust
use ocx_sdk::bootstrap::{self, Options};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let options = Options::new().with_version("0.7.0");
    let found = bootstrap::ensure(&options)?;
    println!("ocx {} at {}", found.version(), found.path().display());
    let ocx = found.into_ocx();
    println!("{}", ocx.about()?.version);
    Ok(())
}
```
<!-- /doc-norun -->

Without `with_version` or `with_channel`, `ensure` takes
`bootstrap::TESTED_OCX`.
That is the version this release was tested against.
`with_channel` takes the latest release of a channel instead, `Stable` or
`Next`.

A download follows these rules:

- Every URL must use `https`. `Error::NotHttps` names a URL that does not.
- The manifest lists the archive and its sha256.
  `ensure` hashes the download and returns `Error::ChecksumMismatch` when the
  digests differ.
  Nothing is installed in that case.
- The binary lands in the SDK's own cache directory, below a per-version and
  per-target path.
- `ensure` edits no `PATH` and no shell profile, and it runs no `ocx self
  setup`.
  It runs only the version command of the new binary.

The default cache root is `$XDG_CACHE_HOME` or `~/.cache` on Linux,
`~/Library/Caches` on macOS and `%LOCALAPPDATA%` on Windows.
`with_cache_dir` replaces it.
A second `ensure` call adopts the cached install, so the archive is downloaded
once.
`with_force(true)` installs a fresh binary beside the old entry.
On Windows the files of the entry are replaced in place when the directory
cannot be renamed.

On Unix the SDK creates its own directories owner-only.
It refuses a directory that is a link, has another owner or allows group write.

On Unix the SDK also refuses a cache root that another user could rename entries
in.
That is a root owned by a user other than you or root.
It is also a root that everyone can write to, unless the sticky bit is set.
A root owned by root is refused when its group can write to it, without the
sticky bit.
When the default root is refused, choose a private directory with
`with_cache_dir`.

A root you own is accepted when its group can write to it, such as `~/.cache`
with a private group.
When that group has other members, the root relies on the checks of the
`ocx-sdk` directory alone.

On Windows the SDK refuses a reparse point and checks nothing else about the
cache directory.
It does not check the owner or the ACL.
The default root under `%LOCALAPPDATA%` is private to your user through the
system's own ACL.
A shared directory passed to `with_cache_dir` is your responsibility: keep it
out of other users' reach.

## Set the options {#options}

Every option resolves in the same order: the setter, then its `OCX_INSTALL_*`
variable, then the default.
An empty variable counts as unset.
`with_environment` replaces the process environment as the source of variables,
which keeps tests exact.

- `with_version` and `OCX_INSTALL_VERSION`: the exact version to download and to
  accept.
- `with_dist_url` and `OCX_INSTALL_DIST_URL`: the manifest URL,
  `https://setup.ocx.sh/dist.json` by default.
- `with_mirror_url` and `OCX_INSTALL_MIRROR_URL`: a mirror that serves the
  archives.
- `with_ca_bundle` and `OCX_INSTALL_CA_BUNDLE`: a PEM bundle that replaces the
  trust store.
- `with_force` and `OCX_INSTALL_FORCE`: install again even when an acceptable
  binary exists.
- `with_channel` has no variable: the latest release of `Stable` or `Next`.
- `with_min_version` has no variable: the lowest acceptable `X.Y.Z`.
- `with_cache_dir` has no variable: the cache root.

`OCX_INSTALL_FORCE` is true for `1`, `true`, `yes` and their upper-case and
capitalised spellings.
The installer script has more knobs, such as `OCX_INSTALL_QUIET` and
`OCX_NO_MODIFY_PATH`.
The SDK reads these variables and ignores them.
They change nothing, because `ensure` prints nothing and edits no profile.

### Treat the environment as a trust boundary {#trust}

The process environment decides where the binary comes from.
`OCX_INSTALL_*` and `OCX_BINARY_PIN` redirect the download or the choice of
binary.
A parent process that you do not trust can set them.
`Options::with_environment` gives you a fixed snapshot instead.
Only the variables you list in it take effect.

### Use a mirror {#mirror}

`with_mirror_url` serves the archives from `<mirror>/<tag>/<filename>`.
The manifest still comes from the dist URL, and the sha256 in it still decides
what is accepted.
A mirror therefore cannot swap in another binary.

### Pin the manifest {#snapshot}

A dist URL whose file name is `<64 hex digits>.json` names a digest-pinned
snapshot.
`ensure` hashes the manifest body and returns `Error::ChecksumMismatch` when it
differs from the name.
Use such a URL when the manifest itself must not change between runs.

### Trust your own CA {#ca-bundle}

`with_ca_bundle` replaces the trust store for the download.
`Found::into_ocx` then hands the same bundle to the `ocx` child as
`OCX_EXTRA_CA_CERTS`.
It does so unless your environment already sets that variable.

### Use a proxy {#proxy}

The download client reads `HTTPS_PROXY`, `ALL_PROXY` and `NO_PROXY`, in lower
case too.
It does not read `HTTP_PROXY`.
An unusable value returns `Error::Proxy`.

## Handle a failure {#failures}

`bootstrap::Error` is `#[non_exhaustive]`.
Each variant's message names the next step, such as the setter that fixes it.
Two cases need your decision:

- `NotFound` and `Incompatible` mean no usable binary exists.
  Install a fitting `ocx`, or call `ensure`.
- `UnsupportedPlatform` means no release exists for the operating system and
  architecture.
  Install `ocx` yourself and set `OCX_BINARY_PIN`.

## See also

- [Run your first pinned tool](quickstart.md): the first call on an installed
  `ocx`.
- [Configure a session](session-config.md): variables for the `ocx` child.
- [Handle errors and retry](errors-and-retry.md): branch on `Error` values.
