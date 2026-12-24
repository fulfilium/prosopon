# Changelog

- Breaking: `components::laws::expanded_is_the_fold` takes the drawing in place of the drawn view, so that it can see that a shut body was never built. Upgrade: pass `|fold, body| …`, which draws your layout in that fold around that body, and drop the `fold` argument; the law draws both folds itself.
- `components::unfolds` draws a `Disclosure` as an item of a list that opens in place: a title of at most three lines while shut, `.lead(control)` beside it, `.fact(key, line)` under it, `.foot(controls)`, and the body. The items stand in a `Ul "unfolding"`.
- Breaking: `Unkeyed::Day` holds the `Days` it offers, which can now end as well as start. Upgrade: write `Unkeyed::Day(Days::since(day))` for `Unkeyed::Day { min: Some(day) }` and `Unkeyed::Day(Days::ANY)` for `Unkeyed::Day { min: None }`. `Days::until(today)` offers the passed days, and `Days::between(first, last)` is `None` when the range is reversed.
- A `Button` that goes somewhere is a link in the page, and is no longer underlined.
- The Typst source field is fitted again when the window is resized, as every field of lines is, and its preview has the padding of a card.
