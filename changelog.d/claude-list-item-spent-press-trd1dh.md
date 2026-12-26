# Changelog

- `components`: `Item::spent(label)` draws the press of a list item once it has nothing left to send. The item keeps its height and its title wraps where it did; the button is not seen, tapped, focused or read aloud. An application that draws `.press(label, never_sent)` and hides that button with a rule of its own calls `.spent(label)` instead, with the press's own label,, and deletes the message and the rule.
