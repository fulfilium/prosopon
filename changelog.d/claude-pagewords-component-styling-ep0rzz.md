# Changelog

- `sentence` draws a run of words with links in it: `sentence(["Belongs to ".into(), link("Ada", "/people/ada")])`. A paragraph is a sentence with no link, has no margin of its own, and its links are as high as `--tap`.
- Breaking: `viewtree::kit::para` is deleted. Write `sentence(words)`; where the page styles the paragraph itself, write `view!{ P "class" [words] }`.
- Breaking: `Line::Facts` holds `Vec<Sentence>`, so a fact of a title may hold a link. `Title::facts` still takes strings; code that reads the facts matches on `Sentence`.
