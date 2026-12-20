#!/usr/bin/env bash
# Writes viewtree.ts, prosopon.ts, components.ts, sourcefield.ts and tileshost.ts, the TypeScript of the contract between a host and a program (and of
# the parts an application takes from `components`), into <dir>
# (default web/src/wire/generated, git-ignored). Each is generated from the Rust by the crates' contract tests, so the
# contract is declared once.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"
out="${1:-web/src/wire/generated}"

scratch="$(mktemp -d)"
TS_RS_EXPORT_DIR="$scratch" cargo test -p viewtree --features host --test contract >&2
TS_RS_EXPORT_DIR="$scratch" cargo test -p prosopon --test contract >&2
TS_RS_EXPORT_DIR="$scratch" cargo test -p components --test contract >&2
TS_RS_EXPORT_DIR="$scratch" cargo test -p sourcefield --test contract >&2
TS_RS_EXPORT_DIR="$scratch" cargo test -p tileshost --test contract >&2
mkdir -p "$out"
for file in viewtree.ts prosopon.ts components.ts sourcefield.ts tileshost.ts; do
  cp "$scratch/$file" "$out/$file"
  chmod u+w "$out/$file"
done
