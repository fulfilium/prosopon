use components::{Go, button, button_unavailable};
use viewtree::optic::Entries;
use viewtree::{Attr, Node, view};

/// A row's name, given once when it is added and never reused, so a row keeps its place in the
/// painted tree, its field's caret and its focus whatever order the rows are in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RowId(pub(crate) u32);

impl RowId {
    /// The name of the row added after `rows` others. Rows are never removed, so no two share one.
    #[must_use]
    pub fn after(rows: usize) -> Self {
        Self(u32::try_from(rows).unwrap_or(u32::MAX))
    }

    #[must_use]
    pub fn key(self) -> String {
        format!("row-{}", self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Row {
    pub id: RowId,
    pub words: String,
}

/// The rows, in the order the person has put them in. A list walks them in that order, each by its name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Rows(pub Vec<Row>);

impl Entries for Rows {
    type Key = RowId;
    type Item = Row;
    fn keys(&self) -> Vec<RowId> {
        self.0.iter().map(|r| r.id).collect()
    }
    fn get(&self, key: &RowId) -> Option<&Row> {
        self.0.iter().find(|r| r.id == *key)
    }
}

/// What a row says; the list adds which row said it (`Node::map`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Said {
    Typed(String),
    Up,
    Down,
}

impl Row {
    /// `first` and `last` stand for the row's place in the list, which only the list knows.
    #[must_use]
    pub fn view(&self, first: bool, last: bool) -> Node<Said> {
        view! { Div "row" [
            view! { Input {
                Attr::Type => "text",
                Attr::AriaLabel => "Words of this row",
                Attr::Value => &self.words,
                Attr::Data("field") => self.id.key(),
            } @input((), |(), words| Said::Typed(words)) },
            if first { button_unavailable("Up", "Already at the top") } else { button("Up", Go::Act(Said::Up)) },
            if last { button_unavailable("Down", "Already at the bottom") } else { button("Down", Go::Act(Said::Down)) },
        ] }
    }
}
