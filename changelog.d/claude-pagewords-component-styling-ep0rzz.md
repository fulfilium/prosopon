# Changelog

- `sentence` draws a run of words with links in it: `sentence(["Belongs to ".into(), link("Ada", "/people/ada")])`. A paragraph is a sentence with no link, has no margin of its own, and its links are as high as `--tap`.
- Breaking: `viewtree::kit::para` is deleted. A paragraph is `sentence(words)`. A page that finds or styles an element of its own writes that element with `view!`, as the apps here now do.
- Breaking: a fact of a title may hold a link: `Title::facts` takes anything that turns into a `Sentence`, strings included. Turn a `Cow<str>`, a `Box<str>` or a `char` into a `String` first.
- On a writing page the title stands after the way back and is no longer centred. A title that does not fit there stands under it, over the page's width. With an act beside the way back, the title is always under the two.
- On a writing page a talk shorter than its page stands at the foot, over the field. Another body with nothing in it now reads from its top, where it stood in the middle before.
- `.shell` and the field under it keep clear of `env(safe-area-inset-left)` and `-right`, and a word with no place to break breaks. A button in a column may now wrap its label.
