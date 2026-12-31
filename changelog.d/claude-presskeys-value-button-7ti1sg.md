# Changelog

- Breaking: every handler a view writes is now a value beside a function that holds nothing, so a press can say what was pressed. `components::Go::Press` holds a `viewtree::node::Handler`; `El::keydown_of` and `Handler::of` are gone. Upgrade: give each listener a value and a function whose first argument is that value, as `.input((), |(), words| …)` or `.press(when, who, Msg::Write)`; write `Go::Press(when, Handler::new(value, f))`, and `keydown(value, f)` where you had `keydown_of(value, f)`.
- Breaking: `viewtree::Attr` has a new variant, `AriaKeyshortcuts`, that only `shortcuts` writes. Upgrade: give a `match` over `Attr` an arm for it.
