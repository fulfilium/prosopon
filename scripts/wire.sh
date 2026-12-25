#!/usr/bin/env bash
# Writes viewtree.ts, prosopon.ts, components.ts, sourcefield.ts and tileshost.ts, the TypeScript of the contract between a host and a program (and of
# the parts an application takes from `components`), and slides.ts, the types the slides' program and its page's script exchange, into <dir>
# (default web/src/wire/generated, git-ignored). Each is generated from the Rust by its crate's `contract::typescript`, so the
# contract is declared once; `crates/wire` writes the files. Beside them it writes components.css, the style sheet a page is served.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

cargo run -q -p wire -- "${1:-web/src/wire/generated}"
