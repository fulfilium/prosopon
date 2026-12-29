# Changelog

- A button that draws in while it is held takes the next press at once. A thing counts as moved when both its top and its middle moved, so a thing drawn smaller or larger about its own middle has not moved.
- `components::button_waiting(shows)` is a button that waits by the view's word: no handler, `aria-disabled` and `data-waiting`, and what it shows says the wait. `button(shows, go)` in the same place is the same element, so the next press on it is taken, once no mark of the host's is on it. No wheel and no veil is drawn on it, also while the host marks it busy.
- Breaking, `viewtree`: `Attr::AriaBusy` is gone. The mark on a control is the host's alone, so no repaint takes it off or keeps it on. A view that set it on a control draws `components::button_waiting` instead; a view that says a part is still being written uses `Attr::Unfinished`.
