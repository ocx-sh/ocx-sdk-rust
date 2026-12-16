#!/usr/bin/env bash
# Run the crate's registry-free build and tests on a Windows host from WSL.
usage() {
  cat <<'USAGE'
Usage: OCX_WINTEST_DIR=<windows path> scripts/wintest.sh [--dry-run] [-- <cargo test arguments>]

Stages the tree under OCX_WINTEST_DIR (a Windows path, e.g. C:\work\ocx-sdk-wintest) and runs the unit tier there
through cmd.exe: `cargo test --locked --all-features` over the lib, the api, bootstrap, bootstrap_net,
bootstrap_parity and bootstrap_windows test binaries, then the doctests. No registry is needed. Arguments after
`--` replace that selection, e.g. `-- --test bootstrap_windows sharing`; keep them free of cmd.exe metacharacters.

  OCX_WINTEST_DIR  required; Windows staging directory. Everything in it but `target` is deleted and replaced on
                   every run, so a rerun reuses the build. It must lie at least three levels below the drive root
                   and its last component must contain `wintest`, e.g. C:\Users\me\ocx-sdk-wintest
  --dry-run        print the commands instead of running them
  --check-stage P  only test the staging guard on the WSL path P (/mnt/c/...), then exit

Exit: 0 pass or skipped (cmd.exe not on PATH), 1 test failure, 2 usage error or a staging path the guard refuses.
USAGE
}
set -euo pipefail

# The stage is deleted before every run, so refuse anything but a dedicated directory: at least three
# components below the drive mount, the last one containing `wintest` (C:\Users and C:\ never qualify).
stage_guard() {
  local stage=${1%/} rel base
  case "$stage" in /mnt/?/*) rel=${stage#/mnt/?/} ;; *) rel= ;; esac
  base=${rel##*/}
  case "/$rel/" in */../* | */./*) rel= ;; esac
  if [ -z "$rel" ] || [ "$(printf '%s' "$rel" | awk -F/ '{ print NF }')" -lt 3 ] || [[ "$base" != *wintest* ]]; then
    echo "wintest: OCX_WINTEST_DIR must be a Windows directory at least three levels below the drive root whose last component contains 'wintest' (got '$1')" >&2
    exit 2
  fi
}

dry=0
case "${1:-}" in
  "" | --) ;;
  --dry-run) dry=1; shift ;;
  --check-stage) [ "$#" -eq 2 ] || { usage >&2; exit 2; }; stage_guard "$2"; echo "wintest: stage path accepted"; exit 0 ;;
  -h | --help) usage; exit 0 ;;
  *) usage >&2; exit 2 ;;
esac
extra=()
if [ "${1:-}" = -- ]; then shift; extra=("$@"); elif [ "$#" -gt 0 ]; then usage >&2; exit 2; fi

if [ -z "${OCX_WINTEST_DIR:-}" ]; then
  echo "wintest: OCX_WINTEST_DIR is not set" >&2
  usage >&2
  exit 2
fi

root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
excl=(--exclude=./target --exclude=./.git --exclude=./.agents --exclude=./site/node_modules --exclude=./site/a11y/node_modules --exclude=./site/dist)
# OCX_WINTEST_DIR may be a Windows path or its /mnt/<drive> form; cmd.exe needs the Windows one.
windir=$OCX_WINTEST_DIR
if command -v wslpath >/dev/null 2>&1; then windir=$(wslpath -w "$(wslpath -u "$OCX_WINTEST_DIR")"); fi
cargo_test="cargo test --locked --all-features"
if [ "${#extra[@]}" -gt 0 ]; then
  command_line="$cargo_test ${extra[*]}"
else
  command_line="$cargo_test --lib --test api --test bootstrap --test bootstrap_net --test bootstrap_parity --test bootstrap_windows && $cargo_test --doc"
fi
run=(cmd.exe /c "cd /d \"$windir\" && $command_line")

if [ "$dry" = 1 ]; then
  if command -v wslpath >/dev/null 2>&1; then stage_guard "$(wslpath -u "$OCX_WINTEST_DIR")"; fi
  echo "delete everything but target below \"\$(wslpath -u '$OCX_WINTEST_DIR')\", creating it if absent"
  echo "tar -C '$root' ${excl[*]} -cf - . | tar -C <staged path> -xf -"
  printf '%q ' "${run[@]}"; echo
  exit 0
fi

if ! command -v cmd.exe >/dev/null 2>&1; then
  echo "skipped: cmd.exe not found"
  exit 0
fi

# Windows processes cannot use a \\wsl$ cwd, so the tree is staged on a Windows drive.
stage=$(wslpath -u "$OCX_WINTEST_DIR")
stage_guard "$stage"
mkdir -p "$stage"
# `target` stays, so a rerun reuses the build; the source tree is replaced whole.
find "$stage" -mindepth 1 -maxdepth 1 ! -name target -exec rm -rf {} +
tar -C "$root" "${excl[@]}" -cf - . | tar -C "$stage" -xf -

if "${run[@]}"; then
  echo "wintest: passed"
else
  echo "wintest: FAILED" >&2
  exit 1
fi
