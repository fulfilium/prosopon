//! The todos alone on a desktop, and what any desktop that holds them asks: what a page of theirs is called and told.

use serde::{Deserialize, Serialize};
use tiles::{Address, Px, Saved, Size};
use tileshost::{Rules, Stage, Standing};

use crate::{Around, Mention, Page, Todo, seed};

/// The lengths of the demo's desktops, in pixels at the 16px root.
pub const RULES: Rules = Rules {
    measures: tiles::Measures {
        divider: Px(16),
        bar: Px(24),
        names: Px(48),
        easy: Size {
            w: Px(340),
            h: Px(420),
        },
        tight: Size {
            w: Px(210),
            h: Px(150),
        },
        tall: Px(320),
    },
    tap: Px(44),
    keep: 8,
};

/// What the page at `page` is called over its window.
#[must_use]
pub fn name(todos: &[Todo], page: Page) -> String {
    match page {
        Page::List => "Todos".into(),
        Page::Todo(n) => todos
            .get(usize::from(n))
            .map_or_else(|| "Not there".into(), |todo| todo.title.clone()),
    }
}

/// The todo whose page the address says, where it says one's.
#[must_use]
pub fn todo(address: &str) -> Option<u8> {
    match Page::parse(address)? {
        Page::Todo(n) => Some(n),
        Page::List => None,
    }
}

/// A desktop of the todos alone, and the todos that its pages say. Both are kept on the device.
pub struct Desk {
    pub stage: Stage<Page>,
    todos: Vec<Todo>,
}

#[derive(Serialize, Deserialize)]
struct Kept {
    desktop: Saved<Page>,
    todos: Vec<Todo>,
}

impl Desk {
    /// The desktop and the todos that a device kept, or the list alone and the todos as they begin where it kept none
    /// that can be read.
    #[must_use]
    pub fn restored(kept: Option<&str>) -> Desk {
        let kept = kept.and_then(|kept| serde_json::from_str::<Kept>(kept).ok());
        let (desktop, todos) = match kept {
            Some(Kept { desktop, todos }) => (Some(desktop), todos),
            None => (None, seed()),
        };
        Desk {
            stage: Stage::restored(desktop, &Page::List, RULES),
            todos,
        }
    }

    /// What the device keeps, as [`Desk::restored`] takes it.
    ///
    /// # Errors
    /// Never: both are plain data.
    pub fn kept(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(&Kept {
            desktop: self.stage.saved(),
            todos: self.todos.clone(),
        })
    }

    /// Where the page in focus stands.
    #[must_use]
    pub fn standing(&self) -> Standing {
        let all = |list: &Page| match list {
            Page::List => (0..).take(self.todos.len()).map(Page::Todo).collect(),
            Page::Todo(_) => Vec::new(),
        };
        self.stage.standing(all, |page| name(&self.todos, *page))
    }

    /// What the page at `address` is called over its window.
    #[must_use]
    pub fn name(&self, address: &str) -> String {
        Page::parse(address).map_or_else(|| "Not there".into(), |page| name(&self.todos, page))
    }

    /// What the page at `address` is told. Alone, a todo mentions nothing.
    #[must_use]
    pub fn around_todo(&self, _address: &str) -> Around {
        let open = self.stage.drawing().open;
        Around {
            todos: self.todos.clone(),
            mentions: Vec::<Mention>::new(),
            open: open.iter().filter_map(|n| todo(&n.page)).collect(),
        }
    }
}
