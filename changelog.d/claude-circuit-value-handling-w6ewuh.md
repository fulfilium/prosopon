# Changelog

- Breaking: `circuits::wasm::Compiled` is `Compiled<S, F>`, with the set and the faces of its circuit, so a type that holds one names them, for example `Compiled<Numbers, On<Sound, f32, f32>>`.
- Breaking: `circuits::wasm::Held` has `of`, which gives the value of the bytes that `bytes` wrote, so a set of your own writes it for each of its kinds. Each kind of a set that compiles also has a `Default`, as a set that runs has.
- Breaking: each row of `circuits::wasm::Record::rows` has its `Lane` after the byte at which it begins, so a pattern on a row takes three parts.
- `Compiled::write::<C, _>` puts an input of the clock `C` into the bytes of a tick and `Compiled::read::<C, _>` takes an output from them, so a program no longer says for itself which byte is which.
