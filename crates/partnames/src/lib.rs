//! `viewtree` for a crate of parts. [`node::el`] and [`view!`] are the library's here, so a part's `"item"` is the class
//! `prosopon-item`, and a page's own names are not exported. The library's crates of parts depend on it and not on `viewtree`.
#![forbid(unsafe_code)]

pub use viewtree::part_view as view;
pub use viewtree::*;

pub mod node {
    pub use viewtree::node::*;
    pub use viewtree::part::el;
}

pub mod part {
    pub use viewtree::part::{LIBRARY, el, el_for};
}

/// The page's `para` and `button` write the page's classes, so a part has `Reading` alone.
pub mod kit {
    pub use viewtree::kit::Reading;
}
