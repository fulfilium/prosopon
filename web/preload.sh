# A page asks early for the typefaces of its look, so that its first words can stand in them: each document at the top of
# the built page "$1" gets a `preload` link for each font that an `@font-face` of `tokens.css` names. The links go at the
# end of the document, where a browser takes them however the rest is written, so nothing in it is looked for.
set -euo pipefail
site="$1"

css="$(sed -z 's#/\*[^*]*\*\+\([^/*][^*]*\*\+\)*/##g' "$site/tokens.css")"
face='@font-face[[:space:]]*\{([^}]*)\}(.*)'
url="url\([[:space:]]*(\"[^\"]*\"|'[^']*'|[^\"'()[:space:]]+)[[:space:]]*\)"
amp='&amp;' quot='&quot;'
links=()
shopt -s nocasematch nullglob
while [[ $css =~ $face ]]; do
  block=${BASH_REMATCH[1]} css=${BASH_REMATCH[2]}
  while [[ $block =~ url\((.*) ]]; do
    block=${BASH_REMATCH[1]}
    if ! [[ "url($block" =~ ^$url ]]; then
      echo "$site/tokens.css: an @font-face has a url( that cannot be read, here: url(${block%%;*}" >&2
      echo "Write it as url(\"name.woff2\"), so that the pages can ask early for that font." >&2
      exit 1
    fi
    href=${BASH_REMATCH[1]#[\"\']}
    href=${href%[\"\']}
    href=${href//&/"$amp"}
    links+=("<link rel=\"preload\" href=\"${href//\"/"$quot"}\" as=\"font\" crossorigin>")
  done
done
((${#links[@]})) || exit 0

pages=("$site"/*.html)
if ((${#pages[@]} == 0)); then
  echo "$site has no .html file, so no page can ask early for the fonts that $site/tokens.css names." >&2
  echo "Put the page's HTML, such as index.html, at the top of the files that the page serves." >&2
  exit 1
fi
for page in "${pages[@]}"; do
  printf '%s\n' "${links[@]}" >>"$page"
done
