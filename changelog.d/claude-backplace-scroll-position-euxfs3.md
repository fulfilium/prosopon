# Changelog

- Going back stands the person where they left, also when they scrolled and left before the next frame. The runtime reads the rows in view as the page is hidden, where before it kept those of the last frame. Applications on the tiles host, or with no `standing`, change nothing.
- Breaking: a `host.Standing` of an application's own says `Hidden` while the page still stands as the person saw it. A host that first removed, moved or restyled the page's element now says `Hidden` first and does that after.
- `plain.mount` takes `box`, for an application whose `#root` scrolls itself.
