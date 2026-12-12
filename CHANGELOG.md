# Changelog

- Add `Keyed::retain`, and `Clone` for `Keyed` and `Pool` and `Debug` for `Keyed`, so a page that holds folds in one can be cloned and printed.
- Add `components::Disclosure`, a header that opens and shuts a body, and `Fold`, its openness as a `Part` a page keeps in a `Keyed`.
- Remove the pair's `Machine` impls, `product!` and `Behaviour::zip`: a composed machine names its parts with `#[derive(Part)]` (now also `every_tick`, on any clock), and `Behaviour::map2` takes the function that names the result.
