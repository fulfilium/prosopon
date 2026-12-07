#!/usr/bin/env bash
# The Prosopon example application (`app/prosopon-example`) in a browser, with no deployment behind it: no box, no
# tailnet, no model. It builds the program to wasm, bundles its page (`web/src/example/main.ts`, which reaches the
# framework in `web/src/prosopon/` alone) and serves both on this machine's loopback.
#
#   web/example/run.sh [<port>]      build into a new directory and serve it (default port 8788)
#   web/example/run.sh build <dir>   build into <dir> and stop (what `nix build .#prosopon-example` runs)
#
# `nix run .#prosopon-example` is the same without a checkout's shell: nix builds the two inputs below and serves the
# result. This script needs `esbuild` and `node` on PATH (`nix develop .#triage`) and nix for its inputs, unless the
# caller passes them:
#   $PROSOPON_EXAMPLE_WASM   the program's module: `web/example.js` and `web/example_bg.wasm` (`.#prosopon-example-wasm`)
#   $PROSOPON_EXAMPLE_TS     the framework's generated types: `viewtree.ts` and `prosopon.ts` (`scripts/wire.sh <dir>`)
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$root"

if [[ -z "${PROSOPON_EXAMPLE_WASM:-}" ]]; then
  echo "==> resolving the module (nix build .#prosopon-example-wasm; no PROSOPON_EXAMPLE_WASM supplied)" >&2
  PROSOPON_EXAMPLE_WASM="$(nix build "$root#prosopon-example-wasm" --no-link --print-out-paths)"
fi
if [[ -z "${PROSOPON_EXAMPLE_TS:-}" ]]; then
  PROSOPON_EXAMPLE_TS="$(mktemp -d "${TMPDIR:-/tmp}/prosopon-example-ts.XXXXXX")"
  echo "==> generating the contract's types into $PROSOPON_EXAMPLE_TS (scripts/wire.sh; no PROSOPON_EXAMPLE_TS supplied)" >&2
  scripts/wire.sh "$PROSOPON_EXAMPLE_TS"
fi

build() {
  local out="$1"
  # Bundled from a copy of what the page imports, so a build never writes into the checkout's `web/src`.
  local scratch
  scratch="$(mktemp -d "${TMPDIR:-/tmp}/prosopon-example-src.XXXXXX")"
  mkdir -p "$scratch/web/src/wire/generated" "$out"
  cp -r web/src/example web/src/prosopon "$scratch/web/src/"
  cp "$PROSOPON_EXAMPLE_TS/viewtree.ts" "$PROSOPON_EXAMPLE_TS/prosopon.ts" "$scratch/web/src/wire/generated/"
  echo "==> esbuild web/src/example/main.ts -> $out/main.js"
  esbuild "$scratch/web/src/example/main.ts" --bundle --minify --format=esm --target=es2022 --external:./example.js --outfile="$out/main.js"
  cp "$PROSOPON_EXAMPLE_WASM/web/example.js" "$PROSOPON_EXAMPLE_WASM/web/example_bg.wasm" web/example/index.html web/example/serve.mjs "$out/"
  chmod u+w "$out"/*
}

if [[ "${1:-}" == "build" ]]; then
  [[ $# -eq 2 ]] || { echo "usage: web/example/run.sh build <dir>" >&2; exit 64; }
  build "$2"
else
  [[ $# -le 1 ]] || { echo "usage: web/example/run.sh [<port>]" >&2; exit 64; }
  site="$(mktemp -d "${TMPDIR:-/tmp}/prosopon-example.XXXXXX")"
  build "$site"
  exec node "$site/serve.mjs" "$site" "${1:-8788}"
fi
