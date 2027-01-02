# Changelog

- `tokens.css` has `--held` for a thing that held and `--kind-1` to `--kind-6` for things to tell apart, by day and by night. A thing that failed is `--danger`.
- A program with a window reads the colours of a look with `look::palette(&look, theme)`, and a Typst document imports them from `look.typ` (`light` and `dark`).
- Breaking: `typeset.of` asks for `files`, what the source imports by path. Add `files: {}`, or the files, to each call.
