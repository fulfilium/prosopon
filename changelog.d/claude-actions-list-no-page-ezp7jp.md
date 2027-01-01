# Changelog

- Breaking, for a list of actions that nothing gives a type: `Can`, `Offers` and `Row` take the instant of a press as a second type parameter, `Moment` by default, and a `let` that no page reads no longer fixes it. Upgrade by writing the type: `let here: Offers<&str> = offers![…]`.
- `Offers::answer(stroke)` reads a list by a key with no page and no moment: it gives the action's `Verb` and `Can`, or `None` where nothing answers the key. A page's keys act by the same reading. A program that is told no instant writes `Offers<Command, ()>` and calls what it gets with `()`.
- No action of the line at the foot (`bottom_line`) is cut. Each row is as high as its tallest action, an arrow's key stands beside the arrow, and actions that do not fit one row go to a second one over it instead of scrolling out of sight.
