# Changelog

- Remove the pair's `Machine` impls, `product!` and `Behaviour::zip`: a composed machine names its parts with `#[derive(Part)]` (now also `every_tick`, on any clock), and `Behaviour::map2` takes the function that names the result.
