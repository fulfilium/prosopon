# Changelog

- Add `components::Field`, one text field for a line, lines that grow, a search and a day, with a `Said` refusal drawn once under it, and `Date`, a day read once. The host grows a field of lines in `web/src/prosopon/grow.ts`.
- Add the `Announce { words, politeness }` effect: the host keeps a polite and an assertive live region, and says the same words twice in a row once.
- `Effect::Toast` takes a `ToastKind` (`Info` or `Error`); an error is announced assertively. `plain.toast` no longer has `role="status"`.
- Add the `AriaInvalid` and `AriaDescribedby` attributes to `viewtree`.
- `Disclosure::drawn` takes a class for its wrapper, after `disclosure`.
- Let a `Disclosure` take a `Header`: words, or drawn nodes with an accessible name.
- Add `components::Folds`, the folds of a page keyed by the page's own keys: `of`, `set`, `replace`, `follow`, and `open_names` and `open_named` for a key that prints and parses.
- Add `Keyed::retain`, and `Clone` for `Keyed` and `Pool` and `Debug` for `Keyed`, so a page that holds folds in one can be cloned and printed.
- Add `components::Disclosure`, a header that opens and shuts a body, and `Fold`, its openness as a `Part` a page keeps in a `Keyed`.
- Remove the pair's `Machine` impls, `product!` and `Behaviour::zip`: a composed machine names its parts with `#[derive(Part)]` (now also `every_tick`, on any clock), and `Behaviour::map2` takes the function that names the result.
