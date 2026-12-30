//! What a host decides about how a desk grows: how many pages a path holds and how many panes stand
//! on the desk, and what a link does with the pages after the one it is on.

use std::num::NonZeroU8;

/// One value for a desk's life: `Desk::new` takes it, and `act`, `arrange`, `print` and `parse` read
/// it from the desk. Start from `Policy::default()`, the rule of Miller columns, and change it with
/// `with_more` and `with_beside`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Policy {
    more: NonZeroU8,
    beside: Beside,
}

/// What a link does with the pages after the one it is on, in its path. Either way the page stands
/// right after that one and takes the focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Beside {
    /// They close, and the page takes their room, so the line after the focused page stays: each
    /// page opens to the right of the page it was opened from and replaces what stood there.
    Replace,
    /// They stay, after the page, which divides the focused page's room with it. In a full path the
    /// page takes the place of the one after the focused page, or of the focused one at the end.
    Insert,
}

impl Policy {
    /// The same policy with `more` as its bound. A `u8` keeps the address reader's nesting, which
    /// the bound limits, shallow for any host.
    #[must_use]
    pub fn with_more(self, more: NonZeroU8) -> Policy {
        Policy { more, ..self }
    }

    #[must_use]
    pub fn with_beside(self, beside: Beside) -> Policy {
        Policy { beside, ..self }
    }

    /// The most pages a path holds after its first one, and the most panes a desk holds beside one.
    /// It is one or more, so a full path has a place for a new page that is not its first, which
    /// names the application the path belongs to.
    #[must_use]
    pub fn more(self) -> NonZeroU8 {
        self.more
    }

    #[must_use]
    pub fn beside(self) -> Beside {
        self.beside
    }

    /// The most pages in a path, and the most panes on a desk.
    pub(crate) fn bound(self) -> usize {
        1 + usize::from(self.more.get())
    }
}

impl Default for Policy {
    fn default() -> Policy {
        Policy {
            more: NonZeroU8::MIN.saturating_add(2),
            beside: Beside::Replace,
        }
    }
}
