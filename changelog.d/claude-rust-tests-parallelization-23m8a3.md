# Changelog

- CI: the tests of `circuits` are a part of their own, `rust tests of circuits`, and `rust tests` runs every other crate of the workspace. A draft pull request runs both.
- Tests compile `wasmi` and `wasmparser` with optimization, the laws of `circuits` translate each module once, and the reads laws of `prosopon-store` no longer build their graph of objects again for each part they compare.
