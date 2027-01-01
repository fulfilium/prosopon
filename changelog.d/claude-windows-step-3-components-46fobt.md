# Changelog

- `components::home` is Home: the applications with a few of their things, and a dot on what is open. It is a column where the screen is wider than high, and else a bar of one row whose first button shows the column over the screen.
- `components::mention` is a link that says what is behind it. `prosopon_todos::Mention::drawn` draws it, where it drew a button and a paragraph.
- Breaking: `components::destinations` and `components::Here` are gone. Call `components::home` with each `Application` and the pages that are open (`Opened`) instead. A page says nothing about which application the person is in.
- Breaking: `tileshost::Stage::arrives` takes the entry's `Front`, and `tileshost::Step` has a `front`. A host writes `front` into the state of the history's entry and passes it back to `arrives`, as `web/src/prosopon/tiles.ts` does.
- Breaking: `tileshost::Press` has a `Home` case. A match over `Press` handles it.
