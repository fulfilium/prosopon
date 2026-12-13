//! The wire types of `Settle`, `Share`, `PointerEvent`, `Inset` and `Key` as TypeScript, written by `tests/contract.rs`, for an
//! application whose page drives a `Settle` through the machine door.

use ts_rs::TS;
use viewtree::contract::module;

use crate::gesture::{Held, PointerEvent, PointerId, PressKey};
use crate::settle::{Event, Question};
use crate::{Inset, Key, Settle, Share};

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
        ],
    )
}
