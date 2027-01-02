# Changelog

- `slider(name, track, at, words, act)` in `components` is a number that a person moves between two ends, with a finger or the browser's keys for a slider. `Track::of(low, high, step)` holds the ends and the step, and answers none when no whole number of steps leads from one end to the other; in a `const` the compiler asks. `act` hears a `viewtree::Slid`: `Moves(n)` at each number that the finger shows, and `Rests(n)` when it lets go. Every `n` is on the track. The Dial page of the example has one.
- Breaking: `viewtree::On` has `Slide` and `viewtree::Listener` has `Slide(Handler<Slid, M>)`, so a `match` over either needs one more arm. To upgrade, a painter of its own hears the `input` and `change` of an `input[type=range]` and reports them as `Slid::print` writes them; `web/src/prosopon/painter.ts` does.
- The catalogue leaves out what only a painter and a test read of a view, such as `Tag::code` and `Node::elements`.
