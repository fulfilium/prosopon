//! The root: the workspaces, one of them in focus. It draws the focused one and has no lines.

/// One or more, one of them in focus. The focused one is the hole of the zipper, so a focus that
/// names no child cannot be written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tabs<T> {
    /// In order.
    pub before: Vec<T>,
    pub focus: T,
    /// In order.
    pub after: Vec<T>,
}

impl<T> Tabs<T> {
    pub fn of(focus: T) -> Tabs<T> {
        Tabs {
            before: Vec::new(),
            focus,
            after: Vec::new(),
        }
    }

    /// `first` and `rest` in order, focused on `at`, or on the last if `at` is past the end.
    pub fn new(first: T, rest: Vec<T>, at: usize) -> Tabs<T> {
        Tabs {
            after: rest,
            ..Tabs::of(first)
        }
        .select(at)
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.before.len() + 1 + self.after.len()
    }

    /// Never true: there is a focused one.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        false
    }

    #[must_use]
    pub fn index(&self) -> usize {
        self.before.len()
    }

    pub fn iter(&self) -> impl Iterator<Item = &T> {
        self.before
            .iter()
            .chain(std::iter::once(&self.focus))
            .chain(&self.after)
    }

    /// The same ones focused on `i`, or on the last if `i` is past the end.
    #[must_use]
    pub fn select(mut self, i: usize) -> Tabs<T> {
        while self.before.len() > i {
            let Some(prev) = self.before.pop() else { break };
            self.after
                .insert(0, std::mem::replace(&mut self.focus, prev));
        }
        while self.before.len() < i && !self.after.is_empty() {
            let next = self.after.remove(0);
            self.before.push(std::mem::replace(&mut self.focus, next));
        }
        self
    }

    /// Each made by `f` from its place among them and itself.
    pub fn map<U>(self, mut f: impl FnMut(usize, T) -> U) -> Tabs<U> {
        let at = self.index();
        let mut before = Vec::with_capacity(at);
        for (i, t) in self.before.into_iter().enumerate() {
            before.push(f(i, t));
        }
        let focus = f(at, self.focus);
        let after = self.after.into_iter().enumerate();
        Tabs {
            before,
            focus,
            after: after.map(|(i, t)| f(at + 1 + i, t)).collect(),
        }
    }

    pub(crate) fn on_focus(self, f: impl FnOnce(T) -> T) -> Tabs<T> {
        Tabs {
            focus: f(self.focus),
            ..self
        }
    }
}
