# Changelog

- A `data-head` that sticks under the application's header (`position: sticky` or `fixed` with a `top`) now counts that `top` in `--head`, so a row or a focused control brought to the top stands below the head and not partly behind it. A host changes nothing in its code.
- A tile's page comes back to the line it was left at, though an application's notice above the page came or went while it was hidden. A page left at its top comes back at its top, with the notice in view. A host changes nothing in its code.
- Back and forward in a page that keeps its place in the address (`sources.address`: viewer, slides) and scrolls the document stand at the line that was read, though a notice above the page came or went meanwhile. A host changes nothing in its code, unless it calls an address's `hear` itself: then it gives the page's element as well.
