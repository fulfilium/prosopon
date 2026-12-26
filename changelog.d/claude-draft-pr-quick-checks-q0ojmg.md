# Changelog

- CI: a draft pull request runs only `clippy`, `rust tests` and `flake checks and typescript`, and its `check` is skipped. Marking it ready runs every part on the same head. A pull request's run is named `draft parts: <title>` or `whole check: <title>`.
