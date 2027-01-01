//! The todos alone on a desktop, and what any desktop that holds them asks: what a page of theirs is called and told.

use prosopon::Never;
use serde::{Deserialize, Serialize};
use tiles::{Address, Px, Saved, Size};
use tileshost::{Rules, Stage, Step};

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

impl tileshost::Desk for Desk {
    type Page = Page;
    type Told = Around;
    /// Alone, the line offers only what the desktop does.
    type Act = Never;
    type Posted = Never;

    /// The list alone and the todos as they begin where the device kept none that can be read.
    fn open(kept: Option<&str>, _: &str) -> Desk {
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

    fn stage(&self) -> &Stage<Page> {
        &self.stage
    }

    fn stage_mut(&mut self) -> &mut Stage<Page> {
        &mut self.stage
    }

    fn name(&self, page: &Page) -> String {
        name(&self.todos, *page)
    }

    /// Alone, a todo mentions nothing.
    fn told(&self, _: &Page) -> Around {
        let open = self.stage.drawing().open;
        Around {
            todos: self.todos.clone(),
            mentions: Vec::<Mention>::new(),
            open: open.iter().filter_map(|n| todo(&n.page)).collect(),
        }
    }

    fn does(&mut self, act: Never) -> Option<Step> {
        match act {}
    }

    fn posted(&mut self, posted: Never) {
        match posted {}
    }

    fn kept(&self) -> Option<String> {
        serde_json::to_string(&Kept {
            desktop: self.stage.saved(),
            todos: self.todos.clone(),
        })
        .ok()
    }

    fn things(&self, list: &Page) -> Vec<Page> {
        match list {
            Page::List => (0..).take(self.todos.len()).map(Page::Todo).collect(),
            Page::Todo(_) => Vec::new(),
        }
    }
}
