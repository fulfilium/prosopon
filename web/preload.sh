# A page asks early for the typefaces of its look, so that its first words can stand in them: each document at the top of
# the built page "$1" gets, for each `@font-face` of `tokens.css`, a `preload` link to its first `url()`.
#
# The links go after the document's opening: a byte order mark, space, comments, the doctype and the `html`, `head`, `meta`
# and `base` tags. A document may have any of these or none, so nothing has to be found. The links then stand in the head,
# where a browser holds the first paint for them.
set -euo pipefail
site="$1"

stop() {
  echo "$site/tokens.css: $1, here: ${2:0:60}" >&2
  echo "Write each font as src: url(\"name.woff2\"), so that the pages can ask early for it." >&2
  exit 1
}

# A CSS string is matched before a comment, so a `/*` inside one stays.
string="\"[^\"]*\"|'[^']*'"
css="$(sed -z -E "s#($string)|/\*[^*]*\*+([^/*][^*]*\*+)*/#\1#g" "$site/tokens.css")"
block="^[[:space:]]*\{(($string|[^}\"'])*)\}"
url="^url\([[:space:]]*(\"[^\"]*\"|'[^']*'|[^\"'()[:space:]]+)[[:space:]]*\)"
amp='&amp;' quot='&quot;'
links=
shopt -s nocasematch nullglob
while [[ $css =~ @font-face(.*) ]]; do
  css=${BASH_REMATCH[1]}
  [[ $css =~ $block ]] || stop "an @font-face has a quote or a { that is not closed" "@font-face$css"
  [[ ${BASH_REMATCH[1]} =~ url\(.* ]] || continue
  from=${BASH_REMATCH[0]}
  [[ $from =~ $url ]] || stop "a url( cannot be read" "$from"
  href=${BASH_REMATCH[1]#[\"\']}
  href=${href%[\"\']}
  href=${href//&/"$amp"}
  links+="<link rel=\"preload\" href=\"${href//\"/"$quot"}\" as=\"font\" crossorigin>"
done
[[ $links ]] || exit 0

pages=("$site"/*.html)
if ((${#pages[@]} == 0)); then
  echo "$site has no .html file, so no page can ask early for the fonts that $site/tokens.css names." >&2
  echo "Put the page's HTML, such as index.html, at the top of the files that the page serves." >&2
  exit 1
fi
opening="^([[:space:]]+|"$'\xef\xbb\xbf'"|<!doctype[^>]*>|<!--([^-]|-[^-]|--+[^->])*--+>|<(html|head|meta|base)([[:space:]/]([^\"'>]|$string)*)?>)"
for page in "${pages[@]}"; do
  # `read` ends well only where it meets a NUL byte, and the page would be cut short there.
  if IFS= read -r -d '' html <"$page"; then
    echo "$page has a NUL byte, so it is not UTF-8 text. Save it as UTF-8." >&2
    exit 1
  fi
  rest=$html
  while [[ $rest =~ $opening ]]; do rest=${rest:${#BASH_REMATCH[0]}}; done
  # A new file, moved over the page: a page that is a link to a file elsewhere leaves that file as it is.
  printf '%s%s%s' "${html:0:${#html}-${#rest}}" "$links" "$rest" >"$page.new"
  mv "$page.new" "$page"
done
