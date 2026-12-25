# Changelog

- `components::Item` can be measured: `item("Ada").measured("62%", share)` draws the value in words and a bar on a scale from none to all. `Places` puts more on the same scale: a line that the bar is held against or falls short of, and a circle where it stood before. A share that is not known draws no bar.
- `components::steps` draws a share over time as a line that is level between events and steps at each, with the caller's named bands beside it and the value and the time at both ends. `Steps` is that line as a value.
- `scene::Share` is `Eq`: it never holds a NaN.
- Breaking: `components::motion::{Kind, Token, ALL}` are private. They exist to write `tokens.css`; read a duration in CSS as `--m-answer`, `--m-leave`, `--m-enter` or `--m-toast`, and in Rust as the constant of its name.
- The catalogue leaves out what the author of a page does not name: the gallery's own list of states, a host's verdicts and `prosopon::verdict`, and a page's `index.html`, whose parts "The order of a page" lists.
- A press on the facts of an item that opens, or on those of `unfolds`, opens it. The facts lay over the target and took the press.
