//! The wire types of `Settle` and `Share` as TypeScript, written by `tests/contract.rs`, for an
//! application whose page drives a `Settle` through the machine door.

use ts_rs::TS;
use viewtree::contract::module;

use crate::settle::{Event, Question};
use crate::{Settle, Share};

/// The module's text: each declaration names only those before it.
#[must_use]
pub fn typescript() -> String {
    module(
        "// GENERATED FROM crates/components BY `cargo test -p components --test contract`. DO NOT EDIT.\n",
        [
            Share::decl(),
            Settle::decl(),
            Event::decl(),
            Question::decl(),
        ],
    )
}
