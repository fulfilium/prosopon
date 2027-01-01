//! An application's name, which stands before the address of each of its pages on a desktop of several
//! applications.

use super::page::Address;

/// An application that may stand beside others on one desktop: `#[derive(Applications)]` of
/// `tileshost` makes one page type of several.
pub trait Application: Address {
    /// ASCII letters, digits and `-`. Of two applications on one desktop, neither name begins the other's:
    /// a page's print may begin with any letter, so the address would not say whose it is.
    const NAME: &'static str;
}

/// The address of `page` on a desktop whose enum has `A` in a case, which is also what another
/// application of that enum writes to mention it.
#[must_use]
pub fn named<A: Application>(page: &A) -> String {
    format!("/{}{}", A::NAME, page.print())
}
