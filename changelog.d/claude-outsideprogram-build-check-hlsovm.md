# Changelog

- The flake's `lib` has `bareWasmOf`, a crate as a wasm module with no `wasm-bindgen`, for an audio worklet.
- The flake's `lib` has `programOf`, a program of an application's workspace for this system.
- The flake's `lib` has `check`, an app that runs the parts of the CI job matrix of the repository it is run in, so an application needs no `scripts/check.sh` of its own.
- `pageOf` bundles a `worker.ts` or `worklet.ts` beside `main.ts` as a script of its own.
- `prosopon-prodrome` and `prosopon-prodrome-json` re-export the Prodrome, so an application names one revision, this repository's. README.md has the lines, and a section that builds a page of your own from nothing.
- `pageOf` adds to `index.html` a `preload` link for each typeface that the page's `tokens.css` names, after its `<link rel="stylesheet" href="tokens.css">`, so an application no longer writes them by hand.
- The flake's `lib` has `appOf`, the app that serves a built page.
