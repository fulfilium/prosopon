# Changelog

- A page with a room that is not held no longer hangs: `floor.ts` hears its own writes, and `scroll.ts` set the room's `hidden` again on every one. A second reading of an unchanged page now writes nothing.
- On a tiled page, a room or a talk in a tile belongs to that tile alone. The window no longer takes it for its own, so it no longer writes a second height to a tile's room, which also hung the page. An application changes nothing.
