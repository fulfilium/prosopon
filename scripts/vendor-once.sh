#!/usr/bin/env bash
# Temporary: the seconds one fixed-output derivation takes to vendor the whole lock. The fake hash makes it fail at the end.
set -uo pipefail
nix flake archive >/dev/null 2>&1
expr='let f = builtins.getFlake (toString ./.); pkgs = f.inputs.nixpkgs.legacyPackages.x86_64-linux; in pkgs'
nix build --impure --no-link --expr "$expr.rustPlatform.fetchCargoVendor { src = ./.; hash = \"\"; }" --dry-run 2>/dev/null
SECONDS=0
nix build --impure --no-link --expr "$expr.rustPlatform.fetchCargoVendor { src = ./.; hash = \"\"; }" 2>&1 | tail -8
echo "measure vendor_once_seconds $SECONDS"
