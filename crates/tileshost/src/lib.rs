//! What a browser host draws of [`tiles`]: the [`Drawing`] an application's view hands to `web/src/prosopon/tiles.ts`,
//! and the [`Shares`] a person set at dividers. The application says, once, what it adds to each leaf
//! ([`Dressed`]); it writes no arithmetic of its own.
#![forbid(unsafe_code)]

mod drawing;
mod shares;
mod told;

pub use drawing::{
    Along, Area, Crumb, Crumbs, Drawing, Drawn, Line, Notch, Opens, Painted, Pinned, Scroller,
    Stands, Undrawn, Way, draw,
};
pub use shares::Shares;

use serde::Serialize;
use tiles::Page;
use ts_rs::TS;

/// A page the host draws: what the application adds to each leaf it hands over, as data the host's
/// page loader and crumb renderer read.
pub trait Dressed: Page {
    /// Its address, its label, its name for the loader: whatever the application's own TypeScript
    /// reads beside the host's.
    type Leaf: Serialize + TS + Clone;
    fn leaf(&self) -> Self::Leaf;
    /// The address that opens the page alone, which a lone pinned leaf's `without` names.
    fn href(&self) -> String;
    /// For a pinned page, the page it is about.
    fn subject(&self) -> Option<Self> {
        None
    }
}

/// The wire's declarations, for the host's generated TypeScript.
pub mod contract {
    use ts_rs::TS;
    use viewtree::contract::module;

    use crate::{
        Along, Area, Crumb, Crumbs, Drawing, Drawn, Line, Notch, Opens, Pinned, Scroller, Stands,
        Undrawn,
    };

    /// The module's text: each declaration names only those before it.
    #[must_use]
    pub fn typescript() -> String {
        module(
            "// GENERATED FROM crates/tileshost BY `cargo test -p tileshost --test contract`. DO NOT EDIT.\n",
            [
                Area::decl(),
                Opens::decl(),
                Scroller::decl(),
                Stands::decl(),
                Along::decl(),
                Notch::decl(),
                Line::decl(),
                Drawn::<()>::decl(),
                Undrawn::<()>::decl(),
                Crumb::<()>::decl(),
                Crumbs::<()>::decl(),
                Pinned::<()>::decl(),
                Drawing::<()>::decl(),
            ],
        )
    }
}
