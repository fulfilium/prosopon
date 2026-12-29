# Changelog

- Breaking: a message of `components::talk` may hold any drawn parts, and what a person does at one is a `Tap`. In the function that gives a `Message`, write `said:` in the place of `words:`. In `lift`, write `|key, Tap::Again|` in the place of `|key, ()|`, and import `components::Tap`. The drawing of a talk of words is the same.
- A reading may add to the last row in view, and end it, while that row says it is being written (`aria-busy`, which `talk` sets for `Bubble::Growing`). Before, each addition waited behind "1 update".
- A talk whose end is in view stays at it while its last message grows, up to the beginning of that message. What a press opens or shuts in a message stays where it is on the glass.
- The example's page `?page=answers` is a talk whose messages hold steps that fold away, a table, a picture, a question with two acts, and an answer that is being written.
