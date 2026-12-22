# Notes for agents and contributors

- The catalogue lists every public item of the library crates: for the crates a page is written with, its signature and the first line of its doc; for the others, its name, and `cargo run -p catalogue -- <crate>` prints one of them whole. `cargo run -p catalogue` prints the catalogue. Read it before you write a type or function an application needs, because the library may already have it.
- It is computed from the sources and is not checked in. `nix build .#catalogue` gives it as a file. `nix flake check` and CI build it, and fail when the sources break a rule of the generator; the command fails in the same way.
- It may not pass 100,000 bytes, because it goes into prompts. When the generator says it is too long, shorten lines or leave items out in `crates/catalogue`; do not drop a crate an application uses.
