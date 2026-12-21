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
