# Changelog

- Breaking, `components`: `--field-edge` is now `--control-edge`, the edge of a control, and a button draws a 2px edge of that colour where it is set (the main button keeps its own). To upgrade, rename the property; where you had set it on `:root` to colour the fields alone, set it on the element around the fields instead.
- Breaking, `components`: `Header` is now `Shows`, what a disclosure's header or a button shows. To upgrade, rename `Header` to `Shows`.
- `components`: a button can show a drawing with a name (`Shows::drawn`), and the drawing is then the button, with its own shape for the target, the press, the ring, the wait and a refusal.
