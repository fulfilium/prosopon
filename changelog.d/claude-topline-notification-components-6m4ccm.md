# Changelog

- Breaking, for a page that draws a `Sheet`: `Sheet::new` takes the `Edge` the sheet stands at where it took the keyboard's `Inset`. To upgrade, ONE way: write `Edge::Foot(inset)` for `inset`. The sheet draws as before.
- Breaking, for a program that keeps `Layers` itself: `Layer::Modal(opener)` is `Layer::Focused(opener)`, because a layer that has the focus and the keys may leave a part of the page free to press. To upgrade, ONE way: rename it.
- A sheet can hang from the head of the page: `Edge::Head`. It opens under what stays there (`data-head`) and ends above what stays at the foot (`data-foot`), so the bar and the tabs can be pressed while it is open. Escape, a tap on its scrim, where the focus goes and comes back, and the way it leaves are those of a sheet at the foot. The host publishes the two edges it lies between: `--head-edge`, the lower edge of what stays at the head, and `--foot`, the top of what stays at the foot. `--head` keeps its meaning, which counts the margin under the head too.
- While a sheet at the head is open, Tab goes round the bar, the sheet and what stays at the foot, and the shortcuts of the bar and of the foot are heard. Under a sheet at the foot nothing of the page is reached, as before.
- The gallery at `?sheets` opens every sheet of the catalogue over a page to write on.
- A layer that opens shows its top: the focus that goes in no longer scrolls it, which cut the title of a sheet with a main act in a low window.
- An app can have one bar for all its pages, always in view: `Topline`. Its middle says what goes on elsewhere (`News`) in the longest form that fits, and a press on it opens or shuts a panel under the bar. It takes the way back and the act of the page, which is given as a `Shell`, and the title of a page to write on. Tabs have a place in it. `page(title, bar, body)` draws the same `Shell` with a bar of its own, as before.
- The recipes example says a refused change in that bar on every page. The rows for refused recipes at the top of the list are gone.
- A press just after a scroll counts. A bar that stays in view was taken for one that had moved, and presses under it were dropped for 500 ms.
- A press on the button of a panel under the bar leaves the focus where it is, so a second press gives a field its focus and its caret back.
