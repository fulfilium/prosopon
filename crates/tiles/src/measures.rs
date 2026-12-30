//! The lengths a host chooses for the arrangement, beside the pages' own.

use super::px::Px;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Measures {
    /// Between two drawn children.
    pub divider: Px,
    /// A crumb row's height.
    pub row: Px,
    /// A crumb's width, which bounds how many crumbs a row shows; zero shows every crumb.
    pub crumb: Px,
    /// The least height of a flowing page in a stack. Pages side by side, and a page alone, take
    /// the height there is: leaving one of them out would give no page more. Zero stacks two pages
    /// at any height.
    pub tall: Px,
}
