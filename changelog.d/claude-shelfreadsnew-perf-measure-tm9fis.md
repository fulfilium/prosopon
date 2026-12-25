# Changelog

- `prosopon-talk` (`nix run .#prosopon-talk`) is a talk of two on a signed shelf, of any length, that takes one letter at a press. `web/e2e/talk-measure.ts` times it on a slowed processor.
- Breaking: `prosopon_store::signed::Shelf::new` takes the root keys that the shelf reads under, after the secret. To upgrade, pass there every key that you pass to `by` or `latest`; for another key they now give nothing.
- A signed shelf keeps the proofs of what it holds and of what each holder has, and continues them over what arrives, so `by` no longer makes them at every call.
- `prosopon_store::signed::added` signs a list of keys into additions to a store.
