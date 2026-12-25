# Changelog

- `components::Item` can be measured: `item("Ada").measured("62%", share)` draws the value in words and a bar on a scale from none to all. `Places` puts more on the same scale: a line that the bar is held against, and a circle where it stood before. A share that is not known draws no bar.
- `components::steps` draws a share over time as a line that is level between events and steps at each, with the caller's named bands beside it and the value and the time at both ends. `Steps` is that line as a value.
- `scene::Share` is `Eq`: it never holds a NaN.
