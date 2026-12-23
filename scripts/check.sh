#!/usr/bin/env bash
# Runs what the CI job `check` runs: every part of the matrix in .github/workflows/ci.yml, read from that file, so the
# list is written once.
#
#   scripts/check.sh                                  every part
#   scripts/check.sh clippy "scenes of example"       the named parts
#
# CI checks your branch merged with master, and only what is committed.
set -euo pipefail
cd "$(git -C "$(dirname "$0")" rev-parse --show-toplevel)"

matrix() {
  nix shell --inputs-from . nixpkgs#yq-go --command yq -r ".jobs.part.strategy.matrix.include[] | $1" .github/workflows/ci.yml
}

parts=("$@")
if ((${#parts[@]} == 0)); then
  names="$(matrix .name)"
  mapfile -t parts <<<"$names"
fi

# Every name is read before the first part runs, so a misspelt one costs no build.
scripts=()
for part in "${parts[@]}"; do
  script="$(PART="$part" matrix 'select(.name == strenv(PART)) | .run')"
  if [[ -z "$script" ]]; then
    echo "no part '$part' in ci.yml; its parts are:" >&2
    matrix .name >&2
    exit 2
  fi
  scripts+=("$script")
done

# The tree is read before the first part: the parts themselves write into it, and a run takes long.
git fetch --quiet origin master || echo "note: could not fetch origin/master" >&2
behind="$(git rev-list --count HEAD..origin/master)"
((behind == 0)) || echo "note: origin/master has $behind commits your branch lacks; CI runs with them." >&2
if [[ -n "$(git status --porcelain)" ]]; then
  echo "note: the tree has changes that are not committed; CI does not see them." >&2
fi
# The browser scenes write the committed pictures.
pictures() { git status --porcelain -- 'web/e2e/*.png'; }
pictures_before="$(pictures)"

failed=()
for i in "${!parts[@]}"; do
  echo "=== ${parts[i]}"
  # The trap stops what a part left running in the background when one of its commands failed.
  nix develop --command bash -euo pipefail -c "trap 'kill \$(jobs -p) 2>/dev/null || true' EXIT
${scripts[i]}" || failed+=("${parts[i]}")
done

if [[ -z "$pictures_before" && -n "$(pictures)" ]]; then
  echo "note: the run changed pictures under web/e2e; if your change draws no page differently: git restore 'web/e2e/*.png'" >&2
fi

if ((${#failed[@]})); then
  printf 'failed: %s\n' "${failed[@]}" >&2
  exit 1
fi
echo "passed: ${parts[*]}"
