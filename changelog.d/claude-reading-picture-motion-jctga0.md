# Changelog

- A page can say that one of its pictures is a reading, a picture whose movement is what it says, as the hand of a clock: `canvas.parts({ ring: { reading: picture } })`. A reading is drawn at each frame also for a person who asked for less motion. A bare function is decoration and stands still for them as before, so no page has to change; a page that changes a part's props at each frame to keep a picture moving writes it as `{ reading: picture }` and drops that code.
