# Changelog

- `clocked::log::Log` holds the state of a set of ordered events that may still come in at any place. `advance(n)` corrects it in at most `n` steps, and `at` answers `Now::Whole` or `Now::Behind`, so nobody takes a state that is behind for one that is not. An event that it cannot take is a `Refused`. `docs/late-values.md` says what it means and what it costs.
- The balancing pole folds at most 256 readings in one turn of the push, where it folded up to about 1300. A reading that a pair of times moves to before one that is settled is taken out and counted as refused. `cargo run --release -p prosopon-balancingpole --example late` prints what a late reading costs.
