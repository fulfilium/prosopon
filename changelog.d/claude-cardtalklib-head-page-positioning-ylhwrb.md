# Changelog

- A `data-head` that sticks under the application's header (`position: sticky` or `fixed` with a `top`) now counts that `top` in `--head`, so a row or a focused control brought to the top stands below the head and not partly behind it. A host changes nothing in its code.
- A tile's page comes back to the line it was left at, though an application's notice above the page came or went while it was hidden. A page left at its top comes back at its top, with the notice in view. A host changes nothing in its code.
