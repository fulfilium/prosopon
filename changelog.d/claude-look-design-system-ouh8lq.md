# Changelog

- `docs/look.md` §11 says what the look takes from the page its rules come from, and links pictures of the recipe box and the gallery as they are and as they would be. Nothing in the library changes yet.
- Breaking: a look is given a ramp, not a colour. To upgrade, write `ramp: Ramp::through(colour)` where your `Look` has `colour`, with `components::look::Ramp`, and write your `tokens.css` again with `tokens_css`.
- The numbers that the look shares with typst-design (the maroon ramp, where its tones stand, the caps on chroma, the contrast that words need, the ratio of the type scale) are written by Typst: `nix run .#typst-design` writes `crates/components/src/typst_design.rs` and `nix flake check` compares it.
- The tones move. `WARM`'s maroon is `#6a001a`, a section's title has it whole by day, and its dashes and diamonds are lighter. In `PLAIN` the main act moves by one step in a channel or three, and a held act is bluer. A colour that a screen lacks has its channels cut off, as Typst does it, where its chroma came down.
