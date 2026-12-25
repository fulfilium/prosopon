# Changelog

- The options of `choice_of_lines` read `--t-read`, the name that replaced `--t-body`; their `font` was invalid and inherited. A test compares the custom properties that `components.css` needs with those that are set.
- Breaking: the look follows `data-theme="light"` or `data-theme="dark"` on the root element, and the system without it. `tokens.css` now also sets `color-scheme`, which `components.css` no longer does, and the text of its dark rules changed. To upgrade, delete any code that splits or reprints the printed text to apply a chosen theme, and set `data-theme` on the root element (none for the system's setting).
