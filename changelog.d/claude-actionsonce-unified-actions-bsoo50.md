# Changelog

- `components::Offers` says what can be done on a page, once: the keys that are heard, the buttons, the line of keys and the sheet for `?` are read from it.
- `viewtree::El::strokes` hears a key pressed anywhere on the page as a `Struck` (a `Stroke`, whether the key is held, and its instant).
- Breaking: `viewtree::Shortcut` is gone, and `El::shortcuts` takes `Stroke`s. Write `Stroke::Char(' ')` for `Shortcut::Space`, and `Stroke::Enter`, `Stroke::PageUp` and `Stroke::PageDown` for the others. `El::shortcuts` only tells a screen reader the keys; it no longer makes them press the element.
- Breaking: `components::Tone::keyed` is gone. Name the action once in the page's `Offers`, draw it with `keys.button(verb)`, or with `keys.button_as(verb, shows, when)` where it shows a drawing or acts as the finger lands, where `keys` comes from one of two calls. A page with the sheet for `?` is `keyboard.with_sheet(offers, Msg::Keys, |keys| page)`, which hears the keys and draws the sheet. A page without one takes `let keys = keyboard.over(offers, Msg::Keys)` and puts `keys.hears` on its outermost element; it has no `?` and no F1. While a sheet at the head is open, a key of the bar or the foot is heard only from a list whose `keys.hears` is on the bar or the foot.
- A `toggle` with `Role::Switch` that is as wide as its column has its track at the column's end, under its thumb.
- The catalogue no longer prints the laws that the parts' tests state; `cargo run -p catalogue -- <crate>` does.
- `prosopon-slides` says what can be done once: `?` lists it with its keys, the presenter has a line of keys, and a press that cannot move says why.
- Breaking: `prosopon::Sub::Keys`, `prosopon::keys` and `sources.keys` are gone, and with them the parameter `K` of `Sub`, `Listening` and `Listens`. Write `Sub<L, W>`, and hear keys in the view with `components::Offers`, or with `El::strokes` for a page that lists none.
- Breaking: `simulator::Deed` has no parameter `Key`, and `simulator::Listening` no type `Key`. Write `Deed<Msg>`, and `Deed::Presses(Stroke::Char(' '))` for a key that the drawn page hears.
