# Changelog

- `rows(parts).answered(answered, empty)` gives rows that a page drew itself what `list` shows: a wait before the answer,
  and the `Empty` when there are none.
- `waiting(said)` is content that is coming: nothing for 300 ms, then the wheel, and `said` for a screen reader.
- Breaking: a list that waits draws `waiting` and no line "Loading…" on the screen. A test that waits for those words on
  the screen waits for the list's `[role=status]` to hold them.
- Breaking: a row's press (`Item::press`) is named "label, title" for a screen reader. A test that finds the button by
  the accessible name "label" finds it by "label, title"; its text is the label as before.
- `Item::current(go)` is `opens(go)` for the row that is open beside the list.
- A link longer than its line wraps as text does, without a gap between its lines.
