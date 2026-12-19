//! The Typst source field as a module of its own: `sourcefield`'s machine, which the page `web/src/source` drives with
//! the host `web/src/prosopon/sourcefield.ts`. An application does the same in its own wasm crate.
#![forbid(unsafe_code)]

#[cfg(target_arch = "wasm32")]
viewtree::export_stepper!(SourceField = sourcefield::SourceField);
