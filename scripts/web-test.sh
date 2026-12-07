#!/usr/bin/env bash
# Runs the TypeScript test files named, from the repository root: each is bundled by esbuild (the imports have no
# extension, which node does not resolve) and run by `node --test`.
#
#   scripts/web-test.sh web/test/framework.test.ts
#   scripts/web-test.sh web/e2e/example.test.ts     the browser scene; needs chromium ($PROSOPON_CHROMIUM names it)
#
# $PROSOPON_E2E_SHOTS: where a failed scene's screenshot goes. $PROSOPON_E2E_WAIT_MS scales every wait.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"
[[ $# -gt 0 ]] || { echo "usage: scripts/web-test.sh <file.test.ts>..." >&2; exit 64; }

out="$(mktemp -d "${TMPDIR:-/tmp}/prosopon-web-test.XXXXXX")"
for file in "$@"; do
  bundle="$out/$(basename "$file" .ts).mjs"
  esbuild "$file" --bundle --platform=node --format=esm --target=es2022 --outfile="$bundle" >&2
  node --test "$bundle"
done
