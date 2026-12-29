# Changelog

- Breaking: a message of `components::talk` may hold any drawn parts, and what a person does at one is a `Tap`. In the function that gives a `Message`, write `said:` in the place of `words:`. In `lift`, write `|key, Tap::Again|` in the place of `|key, ()|`, and import `components::Tap`. The drawing of a talk of words is the same.
