use crate::catalogue::Catalogued;
use std::fmt;
use std::num::{NonZeroU8, NonZeroU16};

use partnames::Attr::{
    self, AriaDescribedby, AriaInvalid, Autocapitalize, Autocomplete, Autocorrect, Class,
    EnterKeyHint, For, Id, Inputmode, Max, Maxlength, Min, Placeholder, Rows, Spellcheck, Type,
    Value,
};
use partnames::node::{El, el, text};
use partnames::{Key, Node, Tag, view};

use crate::go::Go;
use crate::label::Label;
use crate::senses::heard_only;

/// A calendar day. It is read once from the `YYYY-MM-DD` that a date input uses.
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

/// The days a `Day` field offers, both ends included. A range that ends before it starts is no value.
///
/// ```
/// use components::{Date, Days};
/// let (first, last) = (Date::parse("2026-03-01").unwrap(), Date::parse("2026-03-31").unwrap());
/// assert!(Days::between(first, last).is_some());
/// assert_eq!(Days::between(last, first), None);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Days {
    first: Option<Date>,
    last: Option<Date>,
}

impl Days {
    /// Every day.
    pub const ANY: Self = Self {
        first: None,
        last: None,
    };

    /// `first` and every day after it.
    #[must_use]
    pub const fn since(first: Date) -> Self {
        Self {
            first: Some(first),
            last: None,
        }
    }

    /// `last` and every day before it.
    #[must_use]
    pub const fn until(last: Date) -> Self {
        Self {
            first: None,
            last: Some(last),
        }
    }

    /// `first`, `last` and the days between them; `None` when `last` is before `first`.
    #[must_use]
    pub fn between(first: Date, last: Date) -> Option<Self> {
        (first <= last).then_some(Self {
            first: Some(first),
            last: Some(last),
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

/// What a field takes, when it is one line: its keyboard can end it, so it hears `Enter` and `Escape`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Keyed {
    /// One line of words, of at most `most` characters.
    Line { most: Option<NonZeroU16> },
    /// A line the keyboard offers to search with, of at most `most` characters.
    Search { most: Option<NonZeroU16> },
    /// A line of characters, such as a code or a secret, that the keyboard takes as they are typed: it does not
    /// complete, correct or spell-check them, and capitalises them as `case` says. At most `most` characters.
    Verbatim {
        case: Case,
        most: Option<NonZeroU16>,
    },
    /// Digits, such as a number read out from another phone: a phone opens its keyboard of digits. The field takes
    /// what is typed, so the page parses it. At most `most` characters.
    Digits { most: Option<NonZeroU16> },
}

/// What a field takes when the page does not hear its `Enter` and `Escape`: only what is typed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unkeyed {
    /// Words over lines: one line high when empty, growing with its content to `most` lines and then scrolling. `Enter`
    /// starts a new line.
    Lines { most: NonZeroU8 },
    /// One of these days, picked in the browser's own date input. `Enter` is its date picker's.
    Day(Days),
}

/// Either kind, as the laws and the drawing see it.
#[doc(hidden)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnyKind {
    Keyed(Keyed),
    Unkeyed(Unkeyed),
}

impl From<Keyed> for AnyKind {
    fn from(kind: Keyed) -> Self {
        AnyKind::Keyed(kind)
    }
}

impl From<Unkeyed> for AnyKind {
    fn from(kind: Unkeyed) -> Self {
        AnyKind::Unkeyed(kind)
    }
}

/// The kind of a field, which says what the field can hear.
pub trait Kind: Copy + fmt::Debug + Into<AnyKind> {
    /// What a field of this kind hears.
    type Heard: fmt::Debug + 'static;

    /// `control` with the listeners that make each `Heard`.
    #[doc(hidden)]
    fn listening(control: El<Self::Heard>) -> El<Self::Heard>;
}

impl Kind for Keyed {
    type Heard = Heard;

    fn listening(control: El<Heard>) -> El<Heard> {
        control
            .input((), |(), words| Heard::typed(words))
            .keydown((), |(), key| Heard::pressed(key))
    }
}

impl Kind for Unkeyed {
    type Heard = Typed;

    fn listening(control: El<Typed>) -> El<Typed> {
        control.input((), |(), words| Typed(words))
    }
}

/// What the page says of what the field holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Said {
    Quiet,
    /// It does not fit yet. The words keep their room while the person types, and show once the field is left.
    Unfit(String),
    Refused(String),
}

impl Said {
    /// Why the field cannot be taken as it stands.
    fn against(&self) -> Option<&str> {
        match self {
            Said::Quiet => None,
            Said::Unfit(words) | Said::Refused(words) => Some(words),
        }
    }
}

/// The words as they stand in the field, after each change a person makes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Typed(pub String);

/// What a person did in a field of a [`Keyed`] kind. A key held with Ctrl, Meta or Shift is not heard, and keeps the
/// browser's own effect unless an action of the page has it. A heard `Enter` or `Escape` has no effect of the browser's: a `Search` is not cleared by
/// `Escape` unless the page clears it.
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
pub struct Field<K> {
    id: String,
    label: Label,
    kind: K,
    text: String,
    hint: Option<String>,
    prompt: Option<String>,
    said: Said,
}

impl<K: Kind> Field<K> {
    #[must_use]
    pub fn new(
        id: impl Into<String>,
        label: impl Into<Label>,
        kind: K,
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
    /// label stays the field's name; the prompt never replaces it. A `Search` without one says its label there, since its
    /// label is only for a screen reader. A `Day` field draws none: the browser's date input ignores `placeholder`.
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

/// Where a field says its label: over its box, or in it while it is empty, which leaves the label to a screen reader.
#[derive(Clone, Copy)]
enum Named {
    Over,
    Within,
}

/// A field, with the act the page makes of each thing heard in it.
///
/// ```
/// use components::{Field, Heard, Keyed, field};
/// let name = Field::new("name", "Name", Keyed::Line { most: None }, "Ada").hint("As on the door");
/// let view = field(&name, |heard: Heard| heard);
/// ```
#[must_use]
pub fn field<K: Kind, A: 'static>(
    lent: &Field<K>,
    act: impl Fn(K::Heard) -> A + 'static,
) -> Node<A> {
    // A search has no room for a label over it.
    let named = match lent.kind.into() {
        AnyKind::Keyed(Keyed::Search { .. }) => Named::Within,
        AnyKind::Keyed(Keyed::Line { .. } | Keyed::Verbatim { .. } | Keyed::Digits { .. })
        | AnyKind::Unkeyed(_) => Named::Over,
    };
    named_field(lent, named, act)
}

/// The field beside the act that sends it, which has no room for a label over it either.
pub(crate) fn field_within<K: Kind, A: 'static>(
    lent: &Field<K>,
    act: impl Fn(K::Heard) -> A + 'static,
) -> Node<A> {
    let named = match lent.kind.into() {
        // A date input shows no words of ours in its box.
        AnyKind::Unkeyed(Unkeyed::Day(_)) => Named::Over,
        AnyKind::Unkeyed(Unkeyed::Lines { .. }) | AnyKind::Keyed(_) => Named::Within,
    };
    named_field(lent, named, act)
}

fn named_field<K: Kind, A: 'static>(
    lent: &Field<K>,
    named: Named,
    act: impl Fn(K::Heard) -> A + 'static,
) -> Node<A> {
    let described = [
        lent.hint.as_ref().map(|_| lent.hint_id()),
        lent.said.against().map(|_| lent.said_id()),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>();
    let kind: AnyKind = lent.kind.into();
    let tag = match kind {
        AnyKind::Unkeyed(Unkeyed::Lines { .. }) => Tag::Textarea,
        AnyKind::Keyed(_) | AnyKind::Unkeyed(Unkeyed::Day(_)) => Tag::Input,
    };
    let (class, within) = match named {
        Named::Over => ("field", None),
        Named::Within => ("field within", Some(lent.label.words())),
    };
    let said = match lent.said {
        Said::Unfit(_) => "field-said once-left",
        Said::Quiet | Said::Refused(_) => "field-said",
    };
    let typed = el(tag)
        .set(Id, lent.id.as_str())
        .set(Attr::Data("field"), lent.id.as_str())
        .set(Class, "tap field-input")
        .set(Value, lent.text.as_str())
        .set(Placeholder, lent.prompt.as_deref().or(within))
        .set(AriaInvalid, lent.said.against().map(|_| "true"))
        .set(
            AriaDescribedby,
            (!described.is_empty()).then(|| described.join(" ")),
        );
    let typed = match kind {
        AnyKind::Keyed(Keyed::Line { most }) => typed
            .set(Type, "text")
            .set(Maxlength, most.map(|most| most.to_string())),
        AnyKind::Keyed(Keyed::Digits { most }) => typed
            .set(Type, "text")
            .set(Inputmode, "numeric")
            .set(Maxlength, most.map(|most| most.to_string())),
        AnyKind::Keyed(Keyed::Search { most }) => typed
            .set(Type, "search")
            .set(Maxlength, most.map(|most| most.to_string()))
            .set(EnterKeyHint, "search"),
        AnyKind::Keyed(Keyed::Verbatim { case, most }) => typed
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
            ),
        AnyKind::Unkeyed(Unkeyed::Lines { most }) => typed
            .set(Rows, "1")
            .set(Attr::Data("most"), most.to_string()),
        AnyKind::Unkeyed(Unkeyed::Day(days)) => typed
            .set(Type, "date")
            .set(Min, days.first.map(|day| day.to_string()))
            .set(Max, days.last.map(|day| day.to_string())),
    };
    el(Tag::Div)
        .set(Class, class)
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
        .child(K::listening(typed).node())
        .child(lent.said.against().map(|words| {
            el(Tag::P)
                .set(Id, lent.said_id())
                .set(Class, said)
                .child(text(words))
                .node()
        }))
        .node()
        .map(act)
}

/// A field a person can remove. It is one of several of a kind, such as the lines of a list, under a heading that says
/// what they are. It says its label within, and the button beside it is named by what the field holds.
///
/// ```
/// use components::{Field, Go, Heard, Keyed, entry};
/// let oats = Field::new("line-1", "Ingredient", Keyed::Line { most: None }, "80 g oats");
/// let line = entry(&oats, |_: Heard| "typed", Go::Act("removed"));
/// ```
#[must_use]
pub fn entry<K: Kind, A: Clone + 'static>(
    lent: &Field<K>,
    act: impl Fn(K::Heard) -> A + 'static,
    remove: Go<A>,
) -> Node<A> {
    let named = match lent.text.trim() {
        "" => lent.label.words(),
        words => words,
    };
    let words = vec![heard_only(format!("Remove {named}"))];
    let remove = Go::tap(Some(remove), "tap entry-remove", words, |e, _| e);
    view! { Div "entry" [field_within(lent, act), remove] }
}

fn drawn<K: Kind>(field: &Field<K>) -> Node<()> {
    crate::field(field, |_| ())
}

/// The field of each kind, quiet and refused, with its hint and its prompt.
#[must_use]
pub(crate) fn catalogue() -> Vec<Catalogued> {
    let line = || Keyed::Line { most: None };
    let day = Date::parse("2026-03-01").expect("the first of March is a day");
    crate::catalogue::states(
        "field",
        [
            ("line", drawn(&Field::new("name", "Name", line(), "Ada"))),
            (
                "line, empty with a prompt",
                drawn(&Field::new("title", "Title", line(), "").prompt("Call it something")),
            ),
            (
                "line, with a hint",
                drawn(&Field::new("nick", "Nickname", line(), "").hint("What friends call you")),
            ),
            (
                "line, refused",
                drawn(
                    &Field::new("mail", "Address", line(), "ada@example.test")
                        .said(Said::Refused("That address is taken".into())),
                ),
            ),
            (
                "digits that do not fit, once the field is left",
                drawn(
                    &Field::new("time", "Time", Keyed::Digits { most: None }, "4x")
                        .said(Said::Unfit("Time is a whole number of minutes".into())),
                ),
            ),
            (
                "lines",
                drawn(&Field::new(
                    "note",
                    "Note",
                    Unkeyed::Lines {
                        most: std::num::NonZeroU8::MIN.saturating_add(3),
                    },
                    "First line",
                )),
            ),
            (
                "digits",
                drawn(&Field::new(
                    "numbers",
                    "Numbers",
                    Keyed::Digits { most: None },
                    "4821 0937",
                )),
            ),
            (
                "search",
                drawn(&Field::new(
                    "find",
                    "Find",
                    Keyed::Search { most: None },
                    "",
                )),
            ),
            (
                "search, typed in",
                drawn(&Field::new(
                    "found",
                    "Find",
                    Keyed::Search { most: None },
                    "pear",
                )),
            ),
            (
                "verbatim, capitals",
                drawn(&Field::new(
                    "code",
                    "Code",
                    Keyed::Verbatim {
                        case: Case::Capitals,
                        most: None,
                    },
                    "AB12",
                )),
            ),
            (
                "day",
                drawn(&Field::new(
                    "due",
                    "Due",
                    Unkeyed::Day(Days::since(day)),
                    "2026-03-05",
                )),
            ),
            (
                "a day that has passed",
                drawn(&Field::new(
                    "watered",
                    "Last watered",
                    Unkeyed::Day(Days::until(day)),
                    "2026-02-27",
                )),
            ),
        ],
    )
}

/// A field that its form can be without, filled and empty.
#[must_use]
pub(crate) fn entries() -> Vec<Catalogued> {
    let line = || Keyed::Line { most: None };
    let drawn = |field: &Field<Keyed>| entry(field, |_| (), Go::Act(()));
    crate::catalogue::states(
        "entry",
        [
            (
                "filled",
                drawn(&Field::new("oats", "Ingredient", line(), "80 g oats")),
            ),
            (
                "empty",
                drawn(&Field::new("more", "Ingredient", line(), "")),
            ),
        ],
    )
}
