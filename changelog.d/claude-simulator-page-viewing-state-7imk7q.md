# Changelog

- A schedule of the simulator says what a person has in view and when they apply what waits: `Move::Look(who, rows)` names rows by their place among the rows the page draws, and `Move::Apply(who)` presses the bar of what is new. A page that no move looks at shows what it showed before.
- `System::seen(who)` is the model an open page shows, `System::news(who)` what it tells of as new, and `System::rows(who)` what it draws as rows.
- `laws::holds_still` says of any schedule that what a person has in view holds still until they move, that what is held back is told of, and that after the press nothing waits.
- Breaking: `System::seen(who)` of a device's things is now `System::things(who)`. To upgrade, rename each call that reads a device's things.
- Breaking: `Move` has two new variants, `Look` and `Apply`. To upgrade, give each exhaustive `match` on a move an arm for both.
- Breaking: `viewtree::host::Host::news` returns a `News`, not its JSON text. To upgrade, compare or match the value. The exported element still prints JSON.
