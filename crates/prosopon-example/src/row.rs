use viewtree::{Attr, Node, view};

/// A row's name, given once when it is added and never reused, so a row keeps its place in the
/// painted tree, its field's caret and its focus whatever order the rows are in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub id: RowId,
    pub words: String,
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
        view! { Li "row" [
            view! { Input {
                Attr::Type => "text",
                Attr::AriaLabel => "Words of this row",
                Attr::Value => &self.words,
                Attr::Data("field") => self.id.key(),
            } @input(Said::Typed) },
            toward("up", "Up", Said::Up, first),
            toward("down", "Down", Said::Down, last),
        ] }
    }
}

/// A button that moves the row, drawn disabled at the end it moves toward, where it would change nothing.
fn toward(class: &str, label: &str, said: Said, at_end: bool) -> Node<Said> {
    view! { Button {Attr::Type => "button", Attr::Class => class, Attr::Disabled => at_end} @click(said) [label] }
}
