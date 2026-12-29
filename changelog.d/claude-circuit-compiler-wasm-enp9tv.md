# Changelog

- `Circuit::compile` of `circuits` gives a WebAssembly module that plays the circuit, a block of ticks at a time, with the bits of `Circuit::start`. The module has one function for each clock, and keeps its state at the start of its memory, where a program can read it and set it. `docs/circuit-language.md` §8 says how, and §7 has the time of a compiled hammer beside that of the looper's Rust. A set outside the crate compiles when its kinds are `wasm::Held`, as a truth, an `f32` or an `f64`, and its operations are `wasm::Coded`.
