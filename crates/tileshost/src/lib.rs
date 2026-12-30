//! What a browser host draws of [`tiles`]: the [`Drawing`] an application's view hands to `web/src/prosopon/tiles.ts`,
//! and what a person's [`Pull`] at a divider makes of the desk ([`pull`]). The application says, once, what it adds to each leaf
//! ([`Dressed`]); it writes no arithmetic of its own.
#![forbid(unsafe_code)]

mod drawing;
mod read;
mod told;

pub use drawing::{
    Along, App, Area, At, Closes, Crumb, Crumbs, Drawing, Drawn, Line, Opens, Pull, Scroller,
    Stands, Undrawn, Way, draw, pull,
};

use serde::Serialize;
use tiles::Home;
use ts_rs::TS;

/// A page the host draws: what the application adds to each leaf it hands over, as data the host's
/// page loader and crumb renderer read.
pub trait Dressed: Home {
    /// Its address, its label, its name for the loader: whatever the application's own TypeScript
    /// reads beside the host's.
    type Leaf: Serialize + TS + Clone;
    fn leaf(&self) -> Self::Leaf;
}

/// The wire's declarations, for the host's generated TypeScript.
pub mod contract {
    use ts_rs::TS;
    use viewtree::contract::module;

    use crate::{
        Along, App, Area, At, Closes, Crumb, Crumbs, Drawing, Drawn, Line, Opens, Pull, Scroller,
        Stands, Undrawn,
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
                At::decl(),
                Stands::decl(),
                Along::decl(),
                Line::decl(),
                Pull::decl(),
                Closes::<()>::decl(),
                Drawn::<()>::decl(),
                Undrawn::<()>::decl(),
                Crumb::<()>::decl(),
                Crumbs::<()>::decl(),
                App::<()>::decl(),
                Drawing::<()>::decl(),
            ],
        )
    }
}
