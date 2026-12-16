#!/usr/bin/env bash
# Resolve and check without Cargo.lock on the declared MSRV toolchain, as a downstream consumer would.
set -euo pipefail

root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
msrv=$(sed -n 's/^rust-version *= *"\([^"]*\)".*/\1/p' "$root/Cargo.toml" | head -n1)
[ -n "$msrv" ] || { echo "msrv_unlocked: no rust-version in Cargo.toml" >&2; exit 1; }

rustup toolchain install "$msrv" --profile minimal --no-self-update >/dev/null

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
# Copy the tree minus the lock and build output; the shared target dir avoids a second full build tree.
tar -C "$root" --exclude=./target --exclude=./.git --exclude=./.agents --exclude=./site/node_modules \
  --exclude=./site/a11y/node_modules --exclude=./site/dist --exclude=./Cargo.lock -cf - . | tar -C "$work" -xf -

cd "$work"
if ! CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$root/target}" CARGO_RESOLVER_INCOMPATIBLE_RUST_VERSIONS=fallback \
  cargo "+$msrv" check --all-features; then
  echo "msrv_unlocked: unlocked resolution failed on rust $msrv; the failing dependency and its rust-version are named above" >&2
  exit 1
fi
