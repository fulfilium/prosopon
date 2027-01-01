//! One desktop of windows, drawn as a function of a rectangle.
//!
//! A window is a stretch of the way from a page to its application (`Home`), with a focus in it. A
//! `Desktop` is a set of windows in the order in which they had the focus, a binary tree of them, and
//! what each list points at. `act` changes it and reads no rectangle; `picture` says what is drawn
//! where. A page stands at most once, so a page is a name for its place: acts, addresses and running
//! pages are keyed by page, and a window has no other name. Nothing here names a page.
#![forbid(unsafe_code)]

mod act;
mod address;
mod application;
#[doc(hidden)]
pub mod derived;
mod desktop;
mod divider;
mod entry;
mod home;
mod layout;
mod measures;
mod once;
mod page;
mod picture;
mod place;
mod px;
mod running;
mod spot;
mod stretch;
mod tree;
mod up;

pub use act::{Act, Between, Room, Slide, Spot, To, act};
pub use address::{Asked, parse, print};
pub use application::{Application, named};
pub use desktop::{Desktop, Saved, Unfit, load, save};
pub use divider::{Divider, Drawn, Pull};
pub use entry::{Entry, entry};
pub use home::application;
pub use measures::Measures;
pub use page::{Address, Home, Page, Ratio, Shape, Share};
pub use picture::{At, Name, Picture, Placed, Shown, picture};
pub use place::Place;
pub use px::{Axis, Px, Rect, Side, Size};
pub use running::{Fate, Running, Wanted, kept};
pub use spot::spot;
pub use tree::Line;
pub use up::{Up, up};
