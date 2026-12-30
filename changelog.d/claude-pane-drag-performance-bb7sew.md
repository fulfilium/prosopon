# Changelog

- Dragging the line between two panes costs less for each move. `floor.ts` reads the window and every tile before it writes any of them, and no longer reads the page again for its own writes when nothing at its foot moved. It reads what a scroller shows only where that scroller's room is about to shrink, so a move that shrinks no room lays the page out once less.
