# Changelog

- Breaking: a picture of `canvas.parts` is no longer called at each frame. It is drawn again when something it read has changed: its props, its size, the screen's pixels, a colour, a cell, or the time. A picture that reads `now` is drawn at each frame while it is near the screen. To upgrade, give a picture every value that is not in its props as a `canvas.cell`, read it with `seen.read(cell)`, and call `cell.set(value)` when it moves, also when it is the same object. For a person who asked for less motion a cell does not wake decoration, so one whose first value comes late is a reading, or its props change.
- A picture that reads no time asks for no frame while nothing changes, and one far from the screen is not asked. A picture that throws is tried again when something it read changes, not at the next frame.
- The Dial page of the example has a third picture, at rest.
