# The page asks for the typefaces of its look with its first bytes, so its first words can stand in them: in the built page
# at "$1", in each of its documents, each font that `tokens.css` names gets a `preload` link after the link to `tokens.css`.
for face in $(sed -n 's/.*url("\([^"]*\)").*/\1/p' "$1/tokens.css"); do
  sed -i "s|<link rel=\"stylesheet\" href=\"tokens.css\">|&<link rel=\"preload\" href=\"$face\" as=\"font\" crossorigin>|" "$1"/*.html
done
