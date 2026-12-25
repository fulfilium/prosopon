#!/usr/bin/env bash
# Runs what the CI job `check` runs: every part, or the named ones (`scripts/ci-parts.sh` says how).
#
#   scripts/check.sh                                  every part
#   scripts/check.sh clippy "scenes of example"       the named parts
set -euo pipefail
cd "$(git -C "$(dirname "$0")" rev-parse --show-toplevel)"
exec nix run .#check -- "$@"
