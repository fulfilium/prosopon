# Changelog

- Breaking: `viewtree::On` has `Press` and `Down`, `viewtree::Listener` has `Press`, `viewtree::Tag` has `Time` and `components::Go` has `Press`, so a `match` over one of them without `_` needs the new arms. `Go` compares its function pointers by address.
- `El::press(When, f)` and `components::Go::Press` tell a program the `Moment` a finger or a key went down, acting at the click (`When::Release`) or at once (`When::Down`). An element has one act: the last of `click` and `press` set on it stands. A timer of 0 ms that asked for the time of a click can go.
- `components::instant(moment)` is written by the reader's browser, in their zone and language. A time zone passed in as a flag, and a format made by hand, can go.
- The scene harness: `launch` and `suite` take flags of Chromium, `Page::key` holds a key, and `clickNode` counts a press that the page takes as it goes down.
- `components::code` draws a text as a code that a camera reads: `Code::of` makes it from a text once, and it is dark on white in both themes.
- Breaking: `prosopon::Input::Heard` has `id`, the last id the stream's server gave (empty for a key), and `stream.ts` hands it beside the data to `Ends.frame`. A pattern that names every field of `Heard` needs `id` or `..`.
- Breaking: `stream.open` of `web/src/prosopon/stream.ts` returns `{ close, look }`, gives up at once when the browser goes offline, and calls `make` with the last id heard. Call `.close` where the returned function was called; a `Wake` takes `(back, gone)`.
- Breaking: `prosopon::Sub::Stream` holds `from`, of a type the application chooses (`Sub<L, K, W = String>`), where it held `path`. A page reads `source.from`.
- A page with many instants opens sooner: their words come from two formatters made once. A zone that the device changes while the page is open shows after the next load.
- A stream no longer forgets the last id when a socket made anew hears a frame without one, so the next `look` or reconnect asks from there and not from the start.
