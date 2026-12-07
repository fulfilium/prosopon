# Prosopon

A page framework: a page is a model, a pure `update` and a `view`; a small host paints the view and runs the effects the page asks for. Written in Rust, painted by a small TypeScript host. Design: [docs/DESIGN.md](docs/DESIGN.md).

- `crates/viewtree`: the view tree, the keyed diff, the patch format and the runtime
- `crates/tiles`: a tree of pages arranged for a viewport
- `crates/prosopon`: the effects a page asks of its host and the inputs the host answers with
- `crates/prosopon-example`, `web/src/example`: a counter, a keyed list and a block
- `web/src/prosopon`: the painter and the host

## Run the example

```
nix run .#prosopon-example
```

It builds the example and serves it on http://127.0.0.1:8788/ (an argument names another port).

## Test

```
nix develop
cargo test --workspace
scripts/wire.sh && tsc -p web
scripts/web-test.sh web/test/framework.test.ts web/e2e/example.test.ts
```

## Licence

MIT OR Apache-2.0, at your option: [LICENSE-MIT](LICENSE-MIT), [LICENSE-APACHE](LICENSE-APACHE).
