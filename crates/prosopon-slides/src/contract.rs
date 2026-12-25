//! The types this program and its page's script exchange, as TypeScript: `slides.ts`.

use ts_rs::TS;
use viewtree::contract::module;

use crate::{Note, Number, Own, Pages};

/// The module's text.
#[must_use]
pub fn typescript() -> String {
    module(
        "// GENERATED FROM crates/prosopon-slides BY `scripts/wire.sh`. DO NOT EDIT.\nimport type { Waits } from \"./prosopon\"\n",
        [
            Number::decl(),
            Note::decl(),
            Pages::decl(),
            Own::<String>::decl(),
        ],
    )
}
