# Changelog

- `Offers::answer(stroke)` reads a list by a key with no page and no moment: it gives the action and its `Can`, or `None` where nothing answers the key. A page's keys act by the same reading. `Can`, `Offers` and `Row` take the instant of a press as a second type parameter, `Moment` by default, so that a program that is told none writes `Offers<Command, ()>`. A list that nothing gives a type, such as a `let` that is never read by a page, now needs one (`let here: Offers<&str> = offers![…]`).
- The line of actions at the foot (`bottom_line`) cuts nothing. It is as high as its tallest action, an arrow's key stands beside the arrow, and actions that do not fit one line go to a second one instead of scrolling out of sight.
