# Changelog

- A schedule of the simulator says what a person has in view and when they apply what waits: `Move::Look(who, rows)` names rows by their place among the rows the page draws, and `Move::Apply(who)` presses the bar of what is new. A page that no move looks at shows what it showed before.
- `System::seen(who)` is the model an open page shows, `System::news(who)` what it tells of as new, and `System::rows(who)` what it draws as rows.
- `laws::holds_still` says of any schedule that no move but the person's own takes a row they had in view away or moves it, that what is held back is told of, and that after the press nothing waits. What they wrote, in this tab or another of the same device, and what answers their own asks count as theirs.
- Breaking: `System::seen(who)` of a device's things is now `System::things(who)`. To upgrade, rename each call that reads a device's things.
- Breaking: `Move` has two new variants, `Look` and `Apply`. To upgrade, give each exhaustive `match` on a move an arm for both.
- Breaking: `viewtree::host::Host::news` returns a `News`, not its JSON text. To upgrade, compare or match the value. The exported element still prints JSON.
