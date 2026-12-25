# Changelog

- Breaking: the classes, keyframes and containers of the library's parts carry the library's name, so a row is
  `class="prosopon-item"`, and a page's own `.item` or `.place` reaches no part. The custom properties of the look (`--tap`,
  `--s-apart` and the others) keep their names; the properties that one part's rules share are the library's too (`--box` is `--prosopon-box`).
  Upgrade: this command finds the rules of your own sheet that name an old word, in the folder of your page's files (here `web/`):
  `grep -rnE '(\.(action|actions|actions-told|again|against|back|band|bar|before|bubble|button|by|camera-code|checkbox|chevron|chips|choice|count|course|crumbs|destructive|disclosure|dragged|end|end-value|ends|entry|entry-remove|fact|facts|field|field-hint|field-input|field-label|field-said|first|fold|fold-body|grabber|group|heading|instant|item|item-open|item-press|item-title|item-value|label|layout-column|layout-halves|layout-row|layout-stack|layout-tiles|leaving|line|lines|loading|main|masthead|message|mine|next|now|numbered|offline|once-left|over|pile|pile-without|pinned|place|pulled|reached|refused|root|rows|said|scale|scrim|sheet|sheet-act|sheet-layer|shell|shell-bar|short|sourcefield|sourcefield-detail|sourcefield-dropped|sourcefield-editor|sourcefield-entry|sourcefield-hover|sourcefield-item|sourcefield-marked|sourcefield-menu|sourcefield-page|sourcefield-preview|sourcefield-problems|sourcefield-shade|sourcefield-text|stack-badge|stack-box|standing|status|steps|stretch|talk|tap|theirs|tile|tiled|tilelayer|tileline|tilelines|title|titled|toast|toastact|toggle|typeset|typst-page|under|unfolds|unfolds-body|unfolds-fact|unfolds-foot|unfolds-head|unfolds-lead|unfolds-title|unfolds-words|unseen|when|why|within|write|write-foot|writing)|--(beside|box|cross|field-line|field-ring|lead|past|reach|rim|sign|tall)|busy-(dim|show|spin|wait)|enter-here|@container tile)([^[:alnum:]_-]|$)' web/`.
  A rule for an element that your own `view!` makes stays as it is. Delete a rule that was for a part, and set the custom properties of the look
  on an element of your own around the part. Where your own `view!` wrote a word of the library to borrow its look (`Button "tap"`), use the
  part (`components::Button`). A script or a test that looks for a part's element puts `prosopon-` before the class.
- `--control-edge` on an element around a field, or on the root, now sets the colour of the field's edge. Until now the field set it for itself, so only a rule for
  `.field-input` could change it.
- Breaking: the style sheet of the parts is written by `components::stylesheet::components_css()` and is no longer at `web/src/prosopon/components.css`.
  An application built with `outsidePageOf` does nothing and is served it as before. Upgrade, where you copied the file from the sources: run
  `scripts/wire.sh <dir>` and copy `<dir>/components.css`.
- New: the crate `partnames` is `viewtree` for the crates that draw the library's own parts: its `view!` and `el` put the library's name before each class. An
  application's page, and a crate of an application's own parts, go on with `viewtree`.
