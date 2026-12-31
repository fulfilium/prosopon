# Changelog

- `components::Offers` says what can be done on a page, once: the keys that are heard, the buttons, the line of keys and the sheet for `?` are read from it.
- `viewtree::El::strokes` hears a key pressed anywhere on the page as a `Struck` (a `Stroke`, whether the key is held, and its instant).
- Breaking: `viewtree::Shortcut` is gone, and `El::shortcuts` takes `Stroke`s. Write `Stroke::Char(' ')` for `Shortcut::Space`, and `Stroke::Enter`, `Stroke::PageUp` and `Stroke::PageDown` for the others. `El::shortcuts` only tells a screen reader the keys; it no longer makes them press the element.
- Breaking: `components::Tone::keyed` is gone. Name the action once in the page's `Offers`, draw it with `keys.button(verb)`, and put `keys.hears` on the page's outermost element.
- A `toggle` with `Role::Switch` that is as wide as its column has its track at the column's end, under its thumb.
- The catalogue no longer prints the laws that the parts' tests state; `cargo run -p catalogue -- <crate>` does.
