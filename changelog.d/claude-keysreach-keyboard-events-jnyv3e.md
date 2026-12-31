# Changelog

- On an Apple keyboard Command presses the actions that Control presses, and the line and the sheet of keys name them with ⌘. A chord that no action takes stays the browser's.
- `Stroke::keycap()` draws a key's name as the line and the sheet write it, for an application's palette or menu.
- Breaking: Escape in a focused field now reaches the page's keys when the field does not prevent it. To upgrade, call `preventDefault` on each Escape that a hand-written field takes. An `Unkeyed` field takes none, so there is nothing to change for it.
- `press.ts` exports `strike(name, ctrl)`, which gives a key to what one pressed now would be given to, with no keyboard event, and says whether it was taken.
- Before the person has touched any of several tiles, only the first that hears keys is asked for one.
