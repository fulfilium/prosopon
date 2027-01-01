# Changelog

- A program outside this repository gets a desktop of windows from the library: `tileshost::Desk` says what a desk is,
  `tileshost::door!` exports it to the browser, `tileshost::Bar` is the line at the bottom, `prosopon/desktop.ts` is the
  rest of the page, and `components.css` holds its styles.
- A page that is out of view is no longer told of changes; it reads them when it comes back. A name over a window is
  written again when it changes, so a program whose names come from fetched data no longer loads the document again.
- Breaking: `tiles.Spec.start` of `prosopon/tiles.ts` takes no argument, and the host tells the circuit the room itself.
  To upgrade, remove the parameter of your `start` and the call of `room` in it.
- Breaking: the desks of `prosopon-todos` and `prosopon-tiles` implement `tileshost::Desk`, and `restored`, `standing`,
  `name(address)`, `around_todo`, `beside`, `desk(kept)`, `ask`, `asked`, `done` and the bar of
  `prosopon-tiles` are gone. To upgrade, ask a desk through `tileshost::Desk` (`open`, `called`, `told`, `does`) and `Beside::of`.
