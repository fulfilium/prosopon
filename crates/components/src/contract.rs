//! The wire types of `Settle`, `Share`, `PointerEvent`, `Inset`, `Key` and the layer `Stack` as TypeScript, written by `tests/contract.rs`, for an
//! application whose page drives a `Settle` through the machine door.

use ts_rs::TS;
use viewtree::contract::module;

use crate::gesture::{Held, PointerEvent, PointerId, PressKey};
use crate::settle::{Event, Question};
use crate::stack::{Heard, Next, Reading};
use crate::{Inset, Key, Opener, Settle, Share};

/// The module's text: each declaration names only those before it.
#[must_use]
pub fn typescript() -> String {
    module(
        "// GENERATED FROM crates/components BY `cargo test -p components --test contract`. DO NOT EDIT.\n",
        [
            Share::decl(),
            Inset::decl(),
            Key::decl(),
            Settle::decl(),
            Event::decl(),
            Question::decl(),
            PointerId::decl(),
            PressKey::decl(),
            Held::decl(),
            PointerEvent::decl(),
            Opener::decl(),
            // The layer's name is the application's own type, so each is declared over it.
            Heard::<String>::decl(),
            Next::<String>::decl(),
            Reading::<String>::decl(),
        ],
    )
}

const BEGIN: &str = "/* BEGIN motion: written by `cargo test -p components --test contract` from `components::motion`; do not edit. */";
const END: &str = "/* END motion */";

/// `tokens.css` with the block between its two markers replaced by the durations of [`crate::motion::ALL`].
///
/// # Panics
/// When `css` lacks either marker, which is a hand edit of the file.
#[must_use]
pub fn tokens_css(css: &str) -> String {
    use crate::motion::ALL;
    use std::fmt::Write;
    let (head, rest) = css
        .split_once(BEGIN)
        .expect("tokens.css has its BEGIN marker");
    let (_, tail) = rest.split_once(END).expect("tokens.css has its END marker");
    let mut out = format!("{head}{BEGIN}\n:root {{\n");
    for t in ALL {
        writeln!(out, "  {}: {}ms;", t.name, t.ms).expect("a String takes writes");
    }
    out.push_str("}\n\n@media (prefers-reduced-motion: reduce) {\n  :root {\n");
    for t in ALL.iter().filter(|t| t.reduced_ms() != t.ms) {
        writeln!(out, "    {}: {}ms;", t.name, t.reduced_ms()).expect("a String takes writes");
    }
    write!(out, "  }}\n}}\n{END}{tail}").expect("a String takes writes");
    out
}
