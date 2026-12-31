# Changelog

- Dragging the line between two panes costs less, also when the pages are long. The host of the tiles writes only the properties that place a pane (left, top, width, height, padding) and no longer replaces its whole `style`, which dropped the variables that `floor.ts` keeps there and had them written again after each move.
