//! The lengths a host chooses for the picture, beside the pages' own.

use super::px::{Px, Size};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Measures {
    /// Between two drawn windows, and between two drawn pages.
    pub divider: Px,
    /// The grey bar of a line at its end.
    pub bar: Px,
    /// The names over a window.
    pub names: Px,
    /// What a side has, along the line's axis, where a line nobody put stands in the middle.
    pub easy: Size,
    /// The least a person can pull a side to, windows and pages alike. A place is one of
    /// `Place::PARTS`, so beside a page of a few pixels a line that stands still moves by some.
    pub tight: Size,
    /// The comfortable height of a flowing page in a stack.
    pub tall: Px,
}
