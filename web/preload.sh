# A page asks early for the typefaces of its look, so that its first words can stand in them: each document at the top of
# the built page "$1" gets, for each `@font-face` of `tokens.css`, a `preload` link to its first `url()`.
#
# The links go after the document's opening: a byte order mark, space, comments, the doctype and the `html`, `head`, `meta`
# and `base` tags. A document may have any of these or none, so nothing has to be found. The links then stand in the head,
# where a browser holds the first paint for them.
set -euo pipefail
site="$1"

# esbuild reads the CSS: it writes each declaration on a line of its own and each `url()` in one form, and it stops at a
# stylesheet that it cannot read.
css="$(esbuild "$site/tokens.css" --charset=utf8 --log-override:css-syntax-error=error)"
links="$(sed -n '/@font-face {/I,/^ *}/ { /^ *src:/I { s/url(/\n/I; s/^[^\n]*\n\([^)]*\)).*/<link rel="preload" href="\1" as="font" crossorigin>/p } }' <<<"$css")"
[[ $links ]] || exit 0

shopt -s nocasematch
opening="^([[:space:]]+|"$'\xef\xbb\xbf'"|<!doctype[^>]*>|<!--([^-]|-[^-]|--+[^->])*--+>|<(html|head|meta|base)([[:space:]/]([^\"'>]|\"[^\"]*\"|'[^']*')*)?>)"
for page in "$site"/*.html; do
  html="$(cat "$page" && echo .)" # the dot keeps the newlines at the end
  html=${html%.}
  rest=$html
  while [[ $rest =~ $opening ]]; do rest=${rest:${#BASH_REMATCH[0]}}; done
  # A new file, moved over the page: a page that is a link to a file elsewhere leaves that file as it is.
  printf '%s%s%s' "${html:0:${#html}-${#rest}}" "$links" "$rest" >"$page.new"
  mv "$page.new" "$page"
done
