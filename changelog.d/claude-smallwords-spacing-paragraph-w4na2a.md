# Changelog

- A measured row that has facts now has the padding of a row that is read, and on a narrow list its facts no longer begin on its bar. Measured rows without facts are as they were, except that one which says how its last write stands has that padding while it does.
- The mark before a fact that holds a link stands by the fact's words.
- Breaking: `sentence` is told how to say its words. Write `sentence(Telling::Read, words)` where you wrote `sentence(words)`; a paragraph of your own in the small type is now `sentence(Telling::Note, words)`, or `sentence(Telling::Status, words)` where it has the role `status`.
- A sentence holds instants as well as words and links.
- In a sentence or in facts with a link, only the lines that hold a link are now as high as a tap; before, every line was.
