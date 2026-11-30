#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
#
# Runs the browser tests of the editor (tests/e2e, ADR 0082): mouse and keyboard in Chrome against a running
# `freemapper-print edit` and the start page (a start without arguments). They are not part of `cargo test` or of CI: they need Node 22.12 or newer and a Chrome.
#
#   scripts/e2e.sh                       # all tests
#   scripts/e2e.sh --test-name-pattern=undo
#
# CHROME names the browser (Chrome or Chromium); without it the usual places are tried. Arguments go to `node --test`.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"

fail() {
  echo "e2e.sh: $*" >&2
  exit 1
}

command -v node >/dev/null || fail "node is missing; install Node 22.12 or newer"
command -v npm >/dev/null || fail "npm is missing; it comes with Node"
node -e 'const [a, b] = process.versions.node.split(".").map(Number); process.exit(a > 22 || (a === 22 && b >= 12) ? 0 : 1)' ||
  fail "Node $(node --version) is too old; the tests need 22.12 or newer"

if [ -n "${CHROME:-}" ] && [ ! -x "$CHROME" ]; then
  fail "CHROME names $CHROME, which is no program"
fi
if [ -z "${CHROME:-}" ]; then
  for candidate in \
    "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome" \
    "$(command -v google-chrome || true)" "$(command -v chromium || true)" "$(command -v chromium-browser || true)"; do
    if [ -n "$candidate" ] && [ -x "$candidate" ]; then
      CHROME=$candidate
      break
    fi
  done
fi
[ -n "${CHROME:-}" ] && [ -x "$CHROME" ] || fail "no Chrome found; set CHROME to Chrome or Chromium"

if [ ! -d tests/e2e/node_modules/playwright-core ]; then
  (cd tests/e2e && npm ci --ignore-scripts --no-audit --no-fund) || fail "npm ci in tests/e2e failed"
fi

cargo build -p freemapper-print-cli
# The target folder as cargo sees it: CARGO_TARGET_DIR, a .cargo/config.toml, or target/ in the workspace.
target=$(cargo metadata --format-version 1 --no-deps |
  node -e 'let s = ""; process.stdin.on("data", (d) => (s += d)).on("end", () => console.log(JSON.parse(s).target_directory))')
bin="$target/debug/freemapper-print"
[ -x "$bin" ] || fail "no program at $bin after the build"

fixture="$root/tests/fixtures/examples/luebeck-competition-courses"
scratch=$(mktemp -d "${TMPDIR:-/tmp}/freemapper-print-e2e.XXXXXX")
editor=
cleanup() {
  if [ -n "$editor" ] && kill -0 "$editor" 2>/dev/null; then
    kill "$editor" 2>/dev/null || true
    wait "$editor" 2>/dev/null || true
  fi
  rm -rf "$scratch"
}
trap cleanup EXIT

mkdir "$scratch/project"
for file in freemapper-print.toml luebeck.omap freemapper.toml courses.ppen; do
  cp "$fixture/$file" "$scratch/project/"
done

log="$scratch/editor.log"
FREEMAPPER_PRINT_UPDATE=off "$bin" --lang en edit "$scratch/project" --no-browser --port 0 >"$log" 2>&1 &
editor=$!

url=
for _ in $(seq 150); do
  url=$(grep -oE 'http://127\.0\.0\.1:[0-9]+/[A-Za-z0-9_-]+/' "$log" | head -n 1 || true)
  [ -n "$url" ] && break
  kill -0 "$editor" 2>/dev/null || break
  sleep 0.2
done
if [ -z "$url" ]; then
  cat "$log" >&2
  fail "the editor printed no address"
fi

export CHROME
export E2E_URL=$url
export E2E_PROJECT="$scratch/project/freemapper-print.toml"
export E2E_FIXTURE=$fixture
export E2E_BIN=$bin
export E2E_EDITOR_PID=$editor
export E2E_EDITOR_LOG=$log
node --test --test-concurrency=1 "$@" tests/e2e/*.test.mjs
