# Changelog

- Breaking: `components::rows` returns `Rows<M>`, the list as a value, and no longer a `Node<M>`. To upgrade, write `.into()` where a `Node` is wanted.
- `rows(parts).first(n, fold, flip)` shows the first `n` rows and, in the same group, a line that says how many more there are. With `n` rows or fewer it is the plain list.
- `components::wide_tiles` lays parts out in cells of at least 21rem, as many as fit and one on a phone. A page that holds them is 74rem wide.
