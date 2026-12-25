# Changelog

- A talk (`talk`) keeps its end in sight. A page that holds one opens at its end. A reader whose last message is in view sees the next one come into view, and one who has scrolled up is not moved and is told "N new". A message the person sends shows the end from anywhere in the talk, and the messages that waited. The page does this itself, from the `role="log"` that `talk` draws.
- The phone's keyboard is the lowest layer of the foot of a page (`floor.ts`). What a page draws there, such as the box to write in, stands above it, also in a browser that lays the keyboard over the page.
- Breaking: `components::By::Me` holds how far the message has got. Write `By::Me(Reached::Saved)` for a message of which the program says nothing more, or `By::Me(Reached::Further(words))` for one that has got further, for example "With them". The talk says the words once, under the last message they hold for.
- Breaking: `viewtree::scroll::Scroll::End` is gone. Delete the `Effect::Scroll(Scroll::End)` that opened a talk at its end or followed it, because a page with one talk does both itself.
