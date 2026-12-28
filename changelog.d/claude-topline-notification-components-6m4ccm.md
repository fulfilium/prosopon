# Changelog

- Breaking, for a page that draws a `Sheet`: `Sheet::new` takes the `Edge` the sheet stands at where it took the keyboard's `Inset`. To upgrade, ONE way: write `Edge::Foot(inset)` for `inset`. The sheet draws as before.
- Breaking, for a program that keeps `Layers` itself: `Layer::Modal(opener)` is `Layer::Focused(opener)`, because a layer that has the focus and the keys may leave a part of the page free to press. To upgrade, ONE way: rename it.
- A sheet can hang from the head of the page: `Edge::Head`. It opens under what stays there (`data-head`) and ends above what stays at the foot (`data-foot`), so the bar and the tabs can be pressed while it is open. Escape, a tap on its scrim, where the focus goes and comes back, and the way it leaves are those of a sheet at the foot. The host publishes the two edges it lies between: `--head-edge`, the lower edge of what stays at the head, and `--foot`, the top of what stays at the foot. `--head` keeps its meaning, which counts the margin under the head too.
- While a sheet at the head is open, Tab goes round the bar, the sheet and what stays at the foot, and the shortcuts of the bar and of the foot are heard. Under a sheet at the foot nothing of the page is reached, as before.
- The gallery at `?sheets` opens every sheet of the catalogue over a page to write on.
- A layer that opens shows its top: the focus that goes in no longer scrolls it, which cut the title of a sheet with a main act in a low window.
