# Changelog

- `rows(parts).answered(answered, empty)` gives rows that a page drew itself what `list` shows: a wait before the answer,
  and the `Empty` when there are none.
- `waiting(said)` is content that is coming: nothing for 300 ms, then the wheel, and `said` for a screen reader. A list
  that waits draws this where it drew the line "Loading…", so a test that looks for those words finds them in the page
  and not on the screen.
- A row's press (`Item::press`) is named "label, title" for a screen reader. A test that finds the button by its
  accessible name must use that name; its text is the label as before.
- `Item::current(go)` is `opens(go)` for the row that is open beside the list.
- A link longer than its line wraps as text does, without a gap between its lines.
