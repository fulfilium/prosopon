# Changelog

- `components::talk` takes bubbles that the program has already drawn: give `Message<Bubble<A>>` where a message holds a
  card, steps or controls drawn from the program's state. Code that hashed a `Node` to make it `Content` can go. Not a
  breaking change: `talk` now asks for `components::Filling`, which every `Content` is, so nothing else changes. A drawn
  bubble is drawn at every step, so keep a long talk `Content`.
- `talk` keeps a list of `Content` as a lazy part, as before, and builds less for it.
- The documentation of `talk` says how the answer to a person's message stays out of "1 new": give the answer its row,
  with the key that it keeps, when the message is sent. It also says what to do when another message follows that row,
  and when the answer fails.
