#!/usr/bin/env bash
# `served.sh <module> <nix run arguments>`: runs the application, which must serve on 127.0.0.1:8788, and prints the whole
# seconds from that command to the last good answer for its page, its script `main.js` and its wasm `<module>`. A command
# that ends before it serves fails with what it said.
set -euo pipefail

module=$1
shift
log=$(mktemp)
page=$(mktemp)

SECONDS=0
nix run "$@" >"$log" 2>&1 &
server=$!
trap 'kill "$server" 2>/dev/null || true' EXIT

until curl --silent --fail http://127.0.0.1:8788/ --output "$page"; do
  kill -0 "$server" 2>/dev/null || {
    cat "$log" >&2
    exit 1
  }
  sleep 1
done
grep --quiet '<script' "$page"
curl --silent --fail http://127.0.0.1:8788/main.js --output /dev/null
curl --silent --fail "http://127.0.0.1:8788/$module" --output /dev/null
echo "$SECONDS"
