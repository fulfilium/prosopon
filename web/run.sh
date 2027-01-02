#!/usr/bin/env bash
# A Prosopon application in a browser, with no deployment behind it: no server, no model. It builds the application's
# program (`crates/prosopon-<app>`) to wasm, bundles its page (`web/src/<app>/main.ts`, which reaches the framework in
# `web/src/prosopon/` alone) and serves both on this machine's loopback. `<app>` is `counter`, `balancingpole`, `board`, `example`, `slides`, `viewer`, `source`, `tiles`, `hosts`, `gallery`, `recipes` or `talk`.
#
#   web/run.sh <app> [<port>]      build into a new directory and serve it (default port 8788)
#   web/run.sh <app> build <dir>   build into <dir> and stop (what `nix build .#prosopon-<app>` runs). The typesetter in
#                                  it is links into the Nix store, which `nix-collect-garbage` may remove: `cp -rL`
#                                  makes a copy to keep or to take to another machine.
#
# `nix run .#prosopon-<app>` is the same without a checkout's shell: nix builds the three inputs below and serves the
# result. This script needs `esbuild` and `node` on PATH (`nix develop`) and nix for its inputs, unless the caller
# passes them:
#   $PROSOPON_WASM     the program's module: `web/<app>.js` and `web/<app>_bg.wasm` (`.#prosopon-<app>-wasm`)
#   $PROSOPON_TS       what is generated from the Rust: `components.css`, and the types `viewtree.ts`, `prosopon.ts`, `components.ts`, `sourcefield.ts`, `tileshost.ts` and `slides.ts` (`scripts/wire.sh <dir>`)
#   $PROSOPON_ASSETS   what else the page serves, with its links kept (`.#prosopon-<app>-assets`: the typesetter of the deck, the viewer and the source page)
# Every file of `web/<app>/` (its HTML, and any file the page reads) is served beside them.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

[[ $# -ge 1 ]] || { echo "usage: web/run.sh <app> [<port> | build <dir>]" >&2; exit 64; }
app="$1"
shift

if [[ -z "${PROSOPON_WASM:-}" ]]; then
  echo "==> resolving the module (nix build .#prosopon-$app-wasm; no PROSOPON_WASM supplied)" >&2
  PROSOPON_WASM="$(nix build "$root#prosopon-$app-wasm" --no-link --print-out-paths)"
fi
if [[ -z "${PROSOPON_ASSETS:-}" ]]; then
  echo "==> resolving the assets (nix build .#prosopon-$app-assets; no PROSOPON_ASSETS supplied)" >&2
  PROSOPON_ASSETS="$(nix build "$root#prosopon-$app-assets" --no-link --print-out-paths)"
fi
if [[ -z "${PROSOPON_TS:-}" ]]; then
  PROSOPON_TS="$(mktemp -d "${TMPDIR:-/tmp}/prosopon-ts.XXXXXX")"
  echo "==> generating the contract's types into $PROSOPON_TS (scripts/wire.sh; no PROSOPON_TS supplied)" >&2
  scripts/wire.sh "$PROSOPON_TS"
fi

build() {
  local out="$1"
  # Bundled from a copy of what the page imports, so a build never writes into the checkout's `web/src`.
  local scratch
  scratch="$(mktemp -d "${TMPDIR:-/tmp}/prosopon-$app-src.XXXXXX")"
  mkdir -p "$scratch/web/src/wire/generated" "$out"
  cp -r "web/src/$app" web/src/prosopon "$scratch/web/src/"
  cp "$PROSOPON_TS"/*.ts "$scratch/web/src/wire/generated/"
  echo "==> esbuild web/src/$app/main.ts -> $out/main.js"
  esbuild "$scratch/web/src/$app/main.ts" --bundle --minify --format=esm --target=es2022 "--external:./$app.js" --outfile="$out/main.js"
  # A further page of an application (`web/<app>/<name>.html`) has its script in `web/src/<app>/<name>.ts`.
  local html name
  for html in "web/$app"/*.html; do
    name="$(basename "$html" .html)"
    if [[ "$name" != index && -f "web/src/$app/$name.ts" ]]; then
      esbuild "$scratch/web/src/$app/$name.ts" --bundle --minify --format=esm --target=es2022 "--external:./$app.js" --outfile="$out/$name.js"
    fi
  done
  # A page that has a worker (`web/src/<app>/worker.ts`) has it bundled beside the page, as `worker.js`. It may make programs of the same module.
  if [[ -f "web/src/$app/worker.ts" ]]; then
    esbuild "$scratch/web/src/$app/worker.ts" --bundle --minify --format=esm --target=es2022 "--external:./$app.js" --outfile="$out/worker.js"
  fi
  cp "$PROSOPON_WASM/web/$app.js" "$PROSOPON_WASM/web/${app}_bg.wasm" "web/$app/"* web/serve.mjs "$out/"
  cp web/src/prosopon/tokens.css web/src/prosopon/look.typ "$PROSOPON_TS/components.css" "$out/"
  cp -r "$PROSOPON_ASSETS/." "$out/"
  chmod -R u+w "$out"
  bash web/preload.sh "$out"
}

if [[ "${1:-}" == "build" ]]; then
  [[ $# -eq 2 ]] || { echo "usage: web/run.sh <app> build <dir>" >&2; exit 64; }
  build "$2"
else
  [[ $# -le 1 ]] || { echo "usage: web/run.sh <app> [<port>]" >&2; exit 64; }
  site="$(mktemp -d "${TMPDIR:-/tmp}/prosopon-$app.XXXXXX")"
  build "$site"
  exec node "$site/serve.mjs" "$site" "${1:-8788}"
fi
