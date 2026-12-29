# Changelog

- `docs/machine-language.md` is `docs/circuit-language.md` now: what is written in the language is a circuit, and a machine is one of `clocked`, in Rust. The note says one way in: a circuit is written in Rust with values that stand for signals, and there is no parser. It also says what `exponent` and `scale` give for every number, when a number that is written down gets its kind, that `-0` and `0` are two first values, and which class a crossing has.
- `crates/circuits` is new: a circuit written in Rust with values that stand for signals is data. It runs one tick at a time on one clock or on two, its `Display` is its equations, and `restart` gives the circuit that a truth starts again. `docs/circuit-language.md` §7 lists the laws that its tests hold.
- `clocked::wiring::short` is public: the name of a type without its path.
- `Circuit::delay` says after how many ticks a change of one layer of a circuit can be heard in another, `Circuit::work` how many operations a tick takes, and `Circuit::same` which layers of a changed circuit still have the value of a layer of the old one. `Circuit::inputs` and `Circuit::outputs` give the layers to ask about, with their names.
- `circuits::named!` names each `let` in it after itself, so a name is said once. `docs/circuit-language.md` §6 says when a name is worth writing.
- The catalogue lists every exported macro. It left out those written in a private module: `kinded!`, `export_application!`, `export_element!` and `export_machine!`.
