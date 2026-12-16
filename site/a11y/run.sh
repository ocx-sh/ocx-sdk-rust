#!/bin/sh
# ux-quality gate steps 2 to 4 (step 1: no .astro components here) on the served production build.
# Usage: run.sh [--red-demo]. Exports: LD_LIBRARY_PATH / PW_CHROMIUM when the browser needs them (see README.md).
set -eu
cd "$(dirname "$0")"
CHECKS=../../.claude/skills/ux-quality-reference/checks
PORT=${A11Y_PORT:-4321}
BASE=http://127.0.0.1:$PORT

if [ "${1:-}" = "--red-demo" ]; then exec node axe-fixture.mjs --red-demo; fi

[ -d node_modules/playwright-core ] || npm ci --no-audit --no-fund
[ -f ../dist/sitemap-0.xml ] || { echo "a11y: site/dist missing, run task docs:build first" >&2; exit 1; }

launches() {
  node -e 'import("playwright-core").then(async({chromium})=>{const b=await chromium.launch({executablePath:process.env.PW_CHROMIUM||undefined});await b.close()})' >/dev/null 2>&1
}
# A CI runner has root, so the pinned browser and its system libraries are installed here:
# the workflow files are template-owned and cannot carry the step.
if ! launches && [ -n "${CI:-}" ]; then npx playwright-core install --with-deps chromium-headless-shell; fi
# A browser that cannot start must fail the task, never pass silently.
if ! launches; then
  echo "a11y: Chromium cannot start. Install it with: npx playwright-core install --with-deps chromium-headless-shell." >&2
  echo "a11y: Without root, export LD_LIBRARY_PATH (system libraries) and PW_CHROMIUM (browser binary) first." >&2
  exit 1
fi

TMP=$(mktemp -d)
# The preview server daemonises, so killing the pid of the subshell leaves it listening: end whatever holds the port.
stop_server() {
  kill "$SERVER" 2>/dev/null
  if command -v fuser >/dev/null 2>&1; then
    fuser -k "$PORT/tcp" >/dev/null 2>&1
  elif command -v lsof >/dev/null 2>&1; then
    # shellcheck disable=SC2046 # lsof prints one pid per line; splitting into arguments is intended
    kill $(lsof -ti "tcp:$PORT") 2>/dev/null
  fi
}
# set +e: a failing cleanup command must not replace the gate's exit status.
trap 'set +e; stop_server; rm -rf "$TMP"' EXIT
(cd .. && exec node_modules/.bin/astro preview --host 127.0.0.1 --port "$PORT" >"$TMP/preview.log" 2>&1) &
SERVER=$!
for _ in $(seq 1 30); do curl -sf "$BASE/integrations/rust/" >/dev/null && break; sleep 1; done
curl -sf "$BASE/integrations/rust/" >/dev/null || { echo "a11y: preview server did not start on $BASE" >&2; cat "$TMP/preview.log" >&2; exit 1; }

# routes.txt is checked in: the sitemap, reduced to paths.
# page_structure maps routes onto files under its dir, so it reads the build through a base-path symlink.
mkdir -p "$TMP/integrations"
ln -s "$(realpath ../dist)" "$TMP/integrations/rust"
python3 -I "$CHECKS"/page_structure.py --sitemap ../dist/sitemap-0.xml --page-list routes.txt "$TMP"
node axe-fixture.mjs "$BASE" --routes routes.txt --schemes light,dark --states states.json --baseline a11y-baseline.json
# shellcheck disable=SC2046 # routes.txt holds one path per line; splitting into arguments is intended
node ui-matrix.mjs "$BASE" "$TMP/matrix.json" $(cat routes.txt)
