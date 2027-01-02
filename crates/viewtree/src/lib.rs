//! A page's view as data, the keyed diff that paints it, and the patches a painter applies.
#![forbid(unsafe_code)]

#[cfg(feature = "host")]
pub mod answer;
pub mod application;
#[cfg(feature = "host")]
pub mod asks;
#[cfg(feature = "host")]
pub mod at;
#[cfg(feature = "host")]
pub mod circuit;
#[cfg(feature = "host")]
pub mod contract;
pub mod dom;
pub mod finger;
pub mod gap;
#[cfg(feature = "host")]
pub mod host;
pub mod kit;
pub mod laws;
pub mod live;
pub mod node;
pub mod optic;
pub mod page;
pub mod paint;
pub mod part;
pub mod parts;
pub mod patch;
pub mod presses;
pub mod program;
#[cfg(feature = "host")]
pub mod reads;
pub mod replica;
#[cfg(feature = "host")]
pub mod scroll;
pub mod slid;
pub mod state;
pub mod still;
pub mod stroke;
pub mod subpatch;
pub mod subs;
#[cfg(feature = "host")]
pub mod verdict;
#[cfg(feature = "host")]
pub mod wire;

#[cfg(feature = "host")]
pub use answer::{Answer, Beside, Text};
pub use application::{Application, Navigate, Requested};
#[cfg(feature = "host")]
pub use asks::{Answerable, Answerer, Asks, Handle, Kinded};
#[cfg(feature = "host")]
pub use at::{At, Frontier, ReadAt};
pub use finger::{Finger, Phase};
pub use node::{
    Attr, Key, Keying, Kids, Listener, Moment, Node, On, Picked, Printed, Run, Tag, When,
};
pub use paint::{Painter, stays};
pub use parts::View;
pub use patch::Patch;
pub use presses::{Silent, silent_presses, silent_presses_by};
pub use program::{Covered, Frame, Hearing, Program, Runtime, Sealed, Source, Stepped, Whose};
#[cfg(feature = "host")]
pub use scroll::Scroll;
pub use slid::Slid;
pub use still::{News, Path, Still, Window, still};
pub use stroke::{Beat, Stroke, Struck};
pub use subpatch::SubPatch;
pub use subs::Subs;
#[cfg(feature = "host")]
pub use verdict::{Owing, Verdict, Verdicts};
pub use viewtree_derive::Parts;
