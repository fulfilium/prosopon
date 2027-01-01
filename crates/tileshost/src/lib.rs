//! A desktop of [`tiles`] on a screen. A [`Stage`] holds the desktop and what the person sees it at; it answers each press,
//! touch and address with what the history does, and says what to draw ([`Drawing`]). The host places what it is given
//! (`web/src/prosopon/tiles.ts` does so in a browser) and decides nothing. The application says, once, what it adds to
//! each page ([`Dressed`]) and to the desktop ([`Desk`]); [`door!`] exports that to a browser, where
//! `web/src/prosopon/desktop.ts` makes the page.
#![forbid(unsafe_code)]

mod bar;
mod desk;
mod drawing;
mod hand;
mod read;
mod stage;
mod standing;
mod told;

pub use bar::{Bar, Beside, Does, Homes};
pub use desk::{Desk, Door, Offered, Question};
pub use drawing::{
    Along, Area, At, Drawing, Drawn, Held, Line, Name, Out, Rules, Scroller, Stands, Window,
};
pub use hand::{Point, Touch};
pub use read::Written;
pub use stage::{Answer, Entry, Followed, Front, HomeStands, Press, Stage, Step, mention};
pub use standing::{Arrows, Filling, Level, Standing, Turns};
pub use tiles_derive::Applications;

/// What `#[derive(Applications)]` names, so that the crate it is written in needs no dependency for it.
#[doc(hidden)]
pub mod derived {
    pub use {serde, ts_rs};
}

use serde::Serialize;
use tiles::Address;
use ts_rs::TS;

/// A page the host draws: what the application adds to each leaf it hands over, as data the host's page loader and its
/// row of names read.
pub trait Dressed: Address {
    /// Its label, and whatever the application's own TypeScript reads beside the host's.
    type Leaf: Serialize + TS + Clone;
    fn leaf(&self) -> Self::Leaf;
}

/// The wire's declarations, for the host's generated TypeScript.
pub mod contract {
    use ts_rs::TS;
    use viewtree::contract::module;

    use crate::{
        Along, Answer, Area, At, Does, Drawing, Drawn, Entry, Followed, Front, Held, HomeStands,
        Line, Name, Out, Point, Press, Question, Scroller, Stands, Step, Touch, Window,
    };

    /// The module's text: each declaration names only those before it.
    #[must_use]
    pub fn typescript() -> String {
        module(
            "// GENERATED FROM crates/tileshost BY `cargo test -p tileshost --test contract`. DO NOT EDIT.\n",
            [
                Area::decl(),
                Scroller::decl(),
                At::decl(),
                Along::decl(),
                Stands::decl(),
                Held::decl(),
                Line::decl(),
                Name::<()>::decl(),
                Drawn::<()>::decl(),
                Out::<()>::decl(),
                Window::<()>::decl(),
                Drawing::<()>::decl(),
                Point::decl(),
                Touch::decl(),
                Press::decl(),
                Followed::decl(),
                Entry::decl(),
                Front::decl(),
                HomeStands::decl(),
                Step::decl(),
                Answer::decl(),
                Question::<(), ()>::decl(),
                Does::<()>::decl(),
            ],
        )
    }
}
