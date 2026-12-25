#!/usr/bin/env bash
# Runs the parts of the CI job matrix in .github/workflows/ci.yml of the repository it is run in, read from that file, so
# the list is written once. It is `nix run .#check` of an application, and `scripts/check.sh` here.
#
#   nix run .#check                                      every part
#   nix run .#check -- clippy "scenes of example"        the named parts
#
# Each part runs in the repository's `nix develop` shell. A part is its `name` and `run`: the workflow's `env` and other
# steps are not read, and a `run` with `${{ }}`, which only CI fills in, is refused. CI checks your branch merged with the default branch, and only
# what is committed.
set -euo pipefail
top=$(git rev-parse --show-toplevel)
cd "$top"
# For the Nix calls here and in the parts, where the machine's settings do not already allow flakes.
export NIX_CONFIG="${NIX_CONFIG-}
extra-experimental-features = nix-command flakes"

matrix() {
  yq -r ".jobs.part.strategy.matrix.include[] | $1" .github/workflows/ci.yml
}

parts=("$@")
if ((${#parts[@]} == 0)); then
  names="$(matrix .name)"
  if [[ -z "$names" ]]; then
    echo "ci.yml has no parts: a job named part, with strategy.matrix.include entries of name and run" >&2
    exit 2
  fi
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
  # shellcheck disable=SC2016 # the braces are GitHub's, read as they stand
  if [[ "$script" == null || "$script" == *'${{'* ]]; then
    echo "the part '$part' has no run that can run here; it needs one, without \${{ }}" >&2
    exit 2
  fi
  scripts+=("$script")
done

# The tree is read before the first part: the parts themselves write into it, and a run takes long.
if git fetch --quiet origin HEAD; then
  behind="$(git rev-list --count HEAD..FETCH_HEAD)"
  ((behind == 0)) || echo "note: origin's default branch has $behind commits your branch lacks; CI runs with them." >&2
else
  echo "note: could not fetch origin's default branch" >&2
fi
if [[ -n "$(git status --porcelain)" ]]; then
  echo "note: the tree has changes that are not committed; CI does not see them." >&2
fi
# A browser scene writes its committed pictures.
pictures() { git status --porcelain -- '*.png'; }
pictures_before="$(pictures)"

failed=()
for i in "${!parts[@]}"; do
  echo "=== ${parts[i]}"
  # The trap stops what a part left running in the background when one of its commands failed.
  nix develop --command bash -euo pipefail -c "trap 'kill \$(jobs -p) 2>/dev/null || true' EXIT
${scripts[i]}" || failed+=("${parts[i]}")
done

if [[ -z "$pictures_before" && -n "$(pictures)" ]]; then
  echo "note: the run changed pictures; if your change draws no page differently: git restore '*.png'" >&2
fi

if ((${#failed[@]})); then
  printf 'failed: %s\n' "${failed[@]}" >&2
  exit 1
fi
echo "passed: ${parts[*]}"
