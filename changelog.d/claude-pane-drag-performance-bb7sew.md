# Changelog

- Dragging the line between two panes costs less for each move. `floor.ts` reads the window and every tile before it writes any of them, and no longer reads the page a second time for its own writes.
