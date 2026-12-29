# Changelog

- `docs/machine-language.md` is `docs/signals.md` now, and the language is called signals: what is written in it is a program, and a machine is one of `clocked`, in Rust. The note says one way in: a program is written in Rust with values that stand for signals, and there is no parser. It also says what `exponent` and `scale` give for every number, when a number that is written down gets its kind, that `-0` and `0` are two first values, and which class a crossing has.
- `crates/signals` is new: a program written in Rust with values that stand for signals is data. It runs one tick at a time on one clock or on two, its `Display` is its equations, and `restart` gives the program that a truth starts again. `docs/signals.md` §7 lists the laws that its tests hold.
- `clocked::wiring::short` is public: the name of a type without its path.
