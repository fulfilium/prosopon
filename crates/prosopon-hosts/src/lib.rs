//! The browser hosts of `web/src/prosopon` on a page of their own (`web/src/hosts`): the two machines the page needs
//! from Rust, a stack of two named layers and the settle of a mark's share. An application does the same in its own
//! wasm crate with the names of its own layers.
#![forbid(unsafe_code)]

use components::layers::LayerId;
use components::stack::{Named, Stack};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The layers the page has: a sheet over the page, and a page of its own over that.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum Pane {
    Sheet,
    Detail,
}

impl Named for Pane {
    const ALL: &'static [Pane] = &[Pane::Sheet, Pane::Detail];

    fn id(self) -> LayerId {
        LayerId(match self {
            Pane::Sheet => "sheet",
            Pane::Detail => "detail",
        })
    }
}

/// The stack the page's layers keep.
pub type Panes = Stack<Pane, 2>;

#[cfg(target_arch = "wasm32")]
viewtree::export_machine!(Stacking = Panes);

#[cfg(target_arch = "wasm32")]
viewtree::export_machine!(Settling = components::Settle, shown(at: u64));
