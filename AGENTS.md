# Notes for agents and contributors

- `CATALOGUE.md` lists every public item of the library crates: its signature and the first line of its doc. Read it before you write a type or function an application needs, because the library may already have it.
- The file is generated. Do not edit it. After you change a public item, run `cargo run -p catalogue` and commit the result. `cargo run -p catalogue -- --check` tells you whether it is current; `nix flake check` and CI run the same check and fail when the file is stale.
- The file may not pass 100,000 bytes, because it goes into prompts. When the generator says it is too long, shorten lines or leave items out in `crates/catalogue`; do not drop a crate an application uses.
