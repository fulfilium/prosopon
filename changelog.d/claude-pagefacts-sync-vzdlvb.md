# Changelog

- A page keeps its own facts together with what it shares: `prosopon_store::Alongside` puts what the device lacks of both in one letter, which the device keeps in one write. An author says what the facts are, how two join and how they are kept (`prosopon::Facts`).
- Breaking: `Effect::Keep` has no `instead`, and a page's `device_.keep(roots)` takes one argument. A root names the roots that it takes the place of, in `Root::instead`. To upgrade, move the names from the effect to the root that brings what takes their place: `Effect::Keep { ask, roots: vec![Root { instead: names, ..Root::of(whose, thing) }] }`. `Root::of` names none.
