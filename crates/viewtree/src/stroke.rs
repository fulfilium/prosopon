//! A press of a key that an action can ask for, heard wherever the person is on the page.

use crate::node::{Moment, Node};
use crate::part_view as view;

/// One press of a key, with Control (on an Apple keyboard, also Command) or with no other key held. What Shift types is
/// a character of its own.
///
/// A space is `Char(' ')`. A press with Alt, with the Windows key, or of a named key with Shift is the
/// browser's, so there is no value for one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Stroke {
    Char(char),
    /// A small letter, a digit or a sign.
    Ctrl(char),
    Enter,
    Escape,
    Backspace,
    Delete,
    PageUp,
    PageDown,
    Home,
    End,
    Left,
    Right,
    Up,
    Down,
    F1,
}

impl Stroke {
    const NAMED: [Stroke; 13] = [
        Stroke::Enter,
        Stroke::Escape,
        Stroke::Backspace,
        Stroke::Delete,
        Stroke::PageUp,
        Stroke::PageDown,
        Stroke::Home,
        Stroke::End,
        Stroke::Left,
        Stroke::Right,
        Stroke::Up,
        Stroke::Down,
        Stroke::F1,
    ];

    /// The key's name as `KeyboardEvent.key` has it, and as a person reads it on a keyboard.
    fn names(self) -> (String, String) {
        let named = |name: &str, read: &str| (name.to_owned(), read.to_owned());
        match self {
            Stroke::Char(' ') => named(" ", "Space"),
            Stroke::Char(c) => (c.to_string(), c.to_string()),
            Stroke::Ctrl(c) => (c.to_string(), format!("Ctrl {}", c.to_uppercase())),
            Stroke::Enter => named("Enter", "Enter"),
            Stroke::Escape => named("Escape", "Esc"),
            Stroke::Backspace => named("Backspace", "Backspace"),
            Stroke::Delete => named("Delete", "Delete"),
            Stroke::PageUp => named("PageUp", "Page Up"),
            Stroke::PageDown => named("PageDown", "Page Down"),
            Stroke::Home => named("Home", "Home"),
            Stroke::End => named("End", "End"),
            Stroke::Left => named("ArrowLeft", "\u{2190}"),
            Stroke::Right => named("ArrowRight", "\u{2192}"),
            Stroke::Up => named("ArrowUp", "\u{2191}"),
            Stroke::Down => named("ArrowDown", "\u{2193}"),
            Stroke::F1 => named("F1", "F1"),
        }
    }

    /// The keys of a plain keyboard, with and without Control.
    pub(crate) fn each() -> impl Iterator<Item = Stroke> {
        let typed = (' '..='~').map(Stroke::Char);
        let ctrl = ('a'..='z').map(Stroke::Ctrl);
        Self::NAMED.into_iter().chain(typed).chain(ctrl)
    }

    /// The stroke of a key named as `KeyboardEvent.key` names it.
    #[must_use]
    pub fn read(key: &str, ctrl: bool) -> Option<Stroke> {
        let mut chars = key.chars();
        match (chars.next(), chars.next(), ctrl) {
            (Some(c), None, false) => Some(Stroke::Char(c)),
            (Some(c), None, true) => Some(Stroke::Ctrl(c.to_ascii_lowercase())),
            (_, _, false) => Self::NAMED.into_iter().find(|named| named.names().0 == key),
            (_, _, true) => None,
        }
    }

    /// A number for each stroke, so a constant can compare two.
    #[doc(hidden)]
    #[must_use]
    pub const fn code(self) -> u32 {
        // Past the last character, which is 0x10ffff.
        const PAST: u32 = 0x11_0000;
        match self {
            Stroke::Char(c) => c as u32,
            Stroke::Ctrl(c) => PAST + c as u32,
            Stroke::Enter => 2 * PAST,
            Stroke::Escape => 2 * PAST + 1,
            Stroke::Backspace => 2 * PAST + 2,
            Stroke::Delete => 2 * PAST + 3,
            Stroke::PageUp => 2 * PAST + 4,
            Stroke::PageDown => 2 * PAST + 5,
            Stroke::Home => 2 * PAST + 6,
            Stroke::End => 2 * PAST + 7,
            Stroke::Left => 2 * PAST + 8,
            Stroke::Right => 2 * PAST + 9,
            Stroke::Up => 2 * PAST + 10,
            Stroke::Down => 2 * PAST + 11,
            Stroke::F1 => 2 * PAST + 12,
        }
    }

    /// The key as a person reads it on a keyboard that is not Apple's; [`Stroke::keycap`] draws it for both.
    #[must_use]
    pub fn words(self) -> String {
        self.names().1
    }

    /// The key's name as the keyboard in front has it, as the line and the sheet of keys write it. A chord is in the
    /// markup twice, `Ctrl K` and `⌘K`, and the style shows one, since only the browser knows whether the keyboard is
    /// Apple's.
    #[must_use]
    pub fn keycap<M: 'static>(self) -> Node<M> {
        if let Stroke::Ctrl(c) = self {
            view! { Span [
                view! { Span "with-ctrl" [self.words()] },
                view! { Span "with-command" ["\u{2318}", c.to_uppercase().to_string()] },
            ] }
        } else {
            view! { Span [self.words()] }
        }
    }

    /// The key as `aria-keyshortcuts` names it.
    pub(crate) fn aria(self) -> String {
        match self {
            Stroke::Char(' ') => "Space".to_owned(),
            Stroke::Char('+') => "Plus".to_owned(),
            Stroke::Ctrl(c) => format!("Control+{}", c.to_uppercase()),
            other => other.names().0,
        }
    }
}

/// Whether the key just went down, or is held and says so again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Beat {
    First,
    Again,
}

/// A stroke with the instant of its key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Struck {
    pub stroke: Stroke,
    pub beat: Beat,
    pub at: Moment,
}

impl Struck {
    /// A key that goes down at the first instant of 1970, for a test.
    #[must_use]
    pub fn once(stroke: Stroke) -> Self {
        Struck {
            stroke,
            beat: Beat::First,
            at: Moment(0),
        }
    }

    /// As `press.ts` says it, and [`Struck::read`] reads it.
    #[must_use]
    pub fn print(self) -> String {
        let ctrl = if matches!(self.stroke, Stroke::Ctrl(_)) {
            "1"
        } else {
            ""
        };
        let again = match self.beat {
            Beat::First => "",
            Beat::Again => "1",
        };
        [&self.at.print(), again, ctrl, &self.stroke.names().0].join("\0")
    }

    #[must_use]
    pub fn read(words: &str) -> Option<Self> {
        let mut parts = words.splitn(4, '\0');
        let at = Moment::read(parts.next()?)?;
        let beat = if parts.next()?.is_empty() {
            Beat::First
        } else {
            Beat::Again
        };
        let ctrl = !parts.next()?.is_empty();
        let stroke = Stroke::read(parts.next()?, ctrl)?;
        Some(Struck { stroke, beat, at })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_stroke_prints_reads_back() {
        for stroke in Stroke::each() {
            for beat in [Beat::First, Beat::Again] {
                let at = Moment(7);
                let struck = Struck { stroke, beat, at };
                assert_eq!(Struck::read(&struck.print()), Some(struck));
            }
        }
        for unknown in ["7\0\0\0Shift", "7\0\x001\0Enter", "\0\0\0j", "7\0\0"] {
            assert_eq!(Struck::read(unknown), None, "{unknown:?}");
        }
    }
}
