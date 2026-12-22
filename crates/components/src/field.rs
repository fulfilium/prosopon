use crate::catalogue::Catalogued;
use std::fmt;
use std::num::{NonZeroU8, NonZeroU16};

use viewtree::Attr::{
    self, AriaDescribedby, AriaInvalid, Autocapitalize, Autocomplete, Autocorrect, Class,
    EnterKeyHint, For, Id, Maxlength, Min, Placeholder, Rows, Spellcheck, Type, Value,
};
use viewtree::node::{el, text};
use viewtree::{Key, Node, Tag};

use crate::label::Label;

/// A calendar day, read once from the `YYYY-MM-DD` that a date input uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Date {
    year: u16,
    month: u8,
    day: u8,
}

impl Date {
    #[must_use]
    pub fn parse(words: &str) -> Option<Self> {
        let number = |part: &str, width: usize| {
            (part.len() == width && part.bytes().all(|b| b.is_ascii_digit()))
                .then(|| part.parse::<u16>().ok())
                .flatten()
        };
        let mut parts = words.split('-');
        let year = number(parts.next()?, 4)?;
        let month = number(parts.next()?, 2)?;
        let day = number(parts.next()?, 2)?;
        let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
        let last = match month {
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
            4 | 6 | 9 | 11 => 30,
            2 if leap => 29,
            2 => 28,
            _ => return None,
        };
        (parts.next().is_none() && year > 0 && (1..=last).contains(&day)).then_some(Date {
            year,
            month: u8::try_from(month).ok()?,
            day: u8::try_from(day).ok()?,
        })
    }
}

impl fmt::Display for Date {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

/// How a keyboard capitalises words that it takes as typed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Case {
    /// Left as typed, as a secret is.
    AsTyped,
    /// Capitals, as a code that is shown in capitals is.
    Capitals,
}

/// What a field takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// One line of words, of at most `most` characters.
    Line { most: Option<NonZeroU16> },
    /// Words over lines: one line high when empty, growing with its content to `most` lines and then scrolling.
    Lines { most: NonZeroU8 },
    /// A line the keyboard offers to search with, of at most `most` characters.
    Search { most: Option<NonZeroU16> },
    /// A line of characters, such as a code or a secret, that the keyboard takes as they are typed: it does not
    /// complete, correct or spell-check them, and capitalises them as `case` says. At most `most` characters.
    Verbatim {
        case: Case,
        most: Option<NonZeroU16>,
    },
    /// A day, picked in the browser's own date input, not before `min`.
    Day { min: Option<Date> },
}

/// Whether the page refuses what the field holds, and says why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Said {
    Quiet,
    Refused(String),
}

/// The words as they stand in the field, after each change a person makes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Typed(pub String);

/// What a person did in a field that the page hears. `Typed` comes from every kind. `Enter` and `Escape` come only from
/// the one-line kinds (`Line`, `Search` and `Verbatim`): in `Lines` Enter starts a new line, and in `Day` both belong to the
/// browser's date picker, so those two draw no key handler. A key held with Ctrl, Meta or Shift is not heard, and the
/// browser keeps its own effect for it. A heard `Enter` or `Escape` has no effect of the browser's: a `Search` is not
/// cleared by `Escape` unless the page clears it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Heard {
    Typed(Typed),
    Enter,
    Escape,
}

impl Heard {
    fn typed(words: String) -> Self {
        Heard::Typed(Typed(words))
    }

    fn pressed(
        Key {
            name,
            ctrl,
            meta,
            shift,
            ..
        }: Key,
    ) -> Option<Self> {
        if ctrl || meta || shift {
            return None;
        }
        match name.as_str() {
            "Enter" => Some(Heard::Enter),
            "Escape" => Some(Heard::Escape),
            _ => None,
        }
    }
}

/// What a field draws: words, or a day, typed in it. The page holds the text and what it says of it.
/// `id` is the page's key for the field: the host's `Focus` names it, and the hint and the refusal take their ids
/// from it.
#[derive(Debug, Clone)]
pub struct Field {
    id: String,
    label: Label,
    kind: Kind,
    text: String,
    hint: Option<String>,
    prompt: Option<String>,
    said: Said,
}

impl Field {
    #[must_use]
    pub fn new(
        id: impl Into<String>,
        label: impl Into<Label>,
        kind: Kind,
        text: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            kind,
            text: text.into(),
            hint: None,
            prompt: None,
            said: Said::Quiet,
        }
    }

    /// Words under the label that say what the field takes.
    #[must_use]
    pub fn hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    /// Words drawn inside the box while it is empty, for a compact box with no room for a visible label or hint. The
    /// label stays the field's name; the prompt never replaces it. A `Day` field draws none: the browser's date input
    /// ignores `placeholder`.
    #[must_use]
    pub fn prompt(mut self, prompt: impl Into<String>) -> Self {
        self.prompt = Some(prompt.into());
        self
    }

    #[must_use]
    pub fn said(mut self, said: Said) -> Self {
        self.said = said;
        self
    }

    fn hint_id(&self) -> String {
        format!("{}-hint", self.id)
    }

    fn said_id(&self) -> String {
        format!("{}-said", self.id)
    }
}

/// A field, with the act the page makes of each thing heard in it.
///
/// ```
/// use components::{Field, Heard, Kind, field};
/// let name = Field::new("name", "Name", Kind::Line { most: None }, "Ada").hint("As on the door");
/// let view = field(&name, |heard: Heard| heard);
/// ```
#[must_use]
pub fn field<A: 'static>(lent: &Field, act: impl Fn(Heard) -> A + 'static) -> Node<A> {
    let described = [
        lent.hint.as_ref().map(|_| lent.hint_id()),
        matches!(lent.said, Said::Refused(_)).then(|| lent.said_id()),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>();
    let tag = match lent.kind {
        Kind::Lines { .. } => Tag::Textarea,
        Kind::Line { .. } | Kind::Search { .. } | Kind::Verbatim { .. } | Kind::Day { .. } => {
            Tag::Input
        }
    };
    let typed = el(tag)
        .set(Id, lent.id.as_str())
        .set(Attr::Data("field"), lent.id.as_str())
        .set(Class, "tap field-input")
        .set(Value, lent.text.as_str())
        .set(Placeholder, lent.prompt.as_deref())
        .set(
            AriaInvalid,
            matches!(lent.said, Said::Refused(_)).then_some("true"),
        )
        .set(
            AriaDescribedby,
            (!described.is_empty()).then(|| described.join(" ")),
        )
        .input(Heard::typed);
    let typed = match lent.kind {
        Kind::Line { most } => typed
            .set(Type, "text")
            .set(Maxlength, most.map(|most| most.to_string()))
            .keydown(Heard::pressed),
        Kind::Search { most } => typed
            .set(Type, "search")
            .set(Maxlength, most.map(|most| most.to_string()))
            .set(EnterKeyHint, "search")
            .keydown(Heard::pressed),
        Kind::Verbatim { case, most } => typed
            .set(Type, "text")
            .set(Maxlength, most.map(|most| most.to_string()))
            .set(Autocomplete, "off")
            .set(Autocorrect, "off")
            .set(Spellcheck, "false")
            .set(
                Autocapitalize,
                match case {
                    Case::AsTyped => "none",
                    Case::Capitals => "characters",
                },
            )
            .keydown(Heard::pressed),
        Kind::Lines { most } => typed
            .set(Rows, "1")
            .set(Attr::Data("most"), most.to_string()),
        Kind::Day { min } => typed
            .set(Type, "date")
            .set(Min, min.map(|day| day.to_string())),
    };
    el(Tag::Div)
        .set(Class, "field")
        .child(
            el(Tag::Label)
                .set(For, lent.id.as_str())
                .set(Class, "field-label")
                .child(lent.label.nodes())
                .node(),
        )
        .child(lent.hint.as_ref().map(|hint| {
            el(Tag::P)
                .set(Id, lent.hint_id())
                .set(Class, "field-hint")
                .child(text(hint.as_str()))
                .node()
        }))
        .child(typed.node())
        .child(match &lent.said {
            Said::Quiet => None,
            Said::Refused(words) => Some(
                el(Tag::P)
                    .set(Id, lent.said_id())
                    .set(Class, "field-said")
                    .child(text(words.as_str()))
                    .node(),
            ),
        })
        .node()
        .map(act)
}

/// The field of each kind, quiet and refused, with its hint and its prompt.
#[must_use]
pub(crate) fn catalogue() -> Vec<Catalogued> {
    let line = || Kind::Line { most: None };
    let typed = |field: Field| crate::field(&field, |_| ());
    let day = Date::parse("2026-03-01").expect("the first of March is a day");
    crate::catalogue::states(
        "field",
        [
            ("line", typed(Field::new("name", "Name", line(), "Ada"))),
            (
                "line, empty with a prompt",
                typed(Field::new("title", "Title", line(), "").prompt("Call it something")),
            ),
            (
                "line, with a hint",
                typed(Field::new("nick", "Nickname", line(), "").hint("What friends call you")),
            ),
            (
                "line, refused",
                typed(
                    Field::new("mail", "Address", line(), "ada@example.test")
                        .said(Said::Refused("That address is taken".into())),
                ),
            ),
            (
                "lines",
                typed(Field::new(
                    "note",
                    "Note",
                    Kind::Lines {
                        most: std::num::NonZeroU8::MIN.saturating_add(3),
                    },
                    "First line",
                )),
            ),
            (
                "search",
                typed(Field::new("find", "Find", Kind::Search { most: None }, "")),
            ),
            (
                "verbatim, capitals",
                typed(Field::new(
                    "code",
                    "Code",
                    Kind::Verbatim {
                        case: Case::Capitals,
                        most: None,
                    },
                    "AB12",
                )),
            ),
            (
                "day",
                typed(Field::new(
                    "due",
                    "Due",
                    Kind::Day { min: Some(day) },
                    "2026-03-05",
                )),
            ),
        ],
    )
}
