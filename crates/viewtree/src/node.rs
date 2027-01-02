//! The view's vocabulary: closed sets of tags and attributes, text, keyed children, foreign parts.
//! A view builds `Node<M>`; the painter keeps the same type as `Node<M, u32, Never>`, with DOM ids.

use std::any::Any;
use std::cell::OnceCell;
use std::collections::BTreeSet;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::Rc;

use crate::finger::Finger;
use crate::part::{Names, PAGE};
use crate::slid::Slid;
use crate::stroke::{Stroke, Struck};

/// Closed: no `script`, `iframe` or `style`. The wire number is the index in `ALL`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Tag {
    Div,
    Section,
    H2,
    H3,
    P,
    A,
    Button,
    Input,
    Details,
    Summary,
    Code,
    Span,
    H1,
    Ul,
    Li,
    Dl,
    Dt,
    Dd,
    Strong,
    Form,
    Pre,
    Textarea,
    Nav,
    Article,
    Img,
    Label,
    Aside,
    /// `ol`.
    Ol,
    /// A table and its parts, which lay out rows and columns of words and numbers.
    Table,
    Thead,
    Tbody,
    Tr,
    Th,
    Td,
    /// How far a task is along (`value` out of `max`), and where a reading lies in a range (`min`, `max`, `value`), as the
    /// browser draws each.
    Progress,
    Meter,
    Time,
    /// A film from a path the page serves (`src`). A browser starts one by itself only when it is `muted`.
    Video,
}

impl Tag {
    pub const ALL: [Tag; 38] = [
        Tag::Div,
        Tag::Section,
        Tag::H2,
        Tag::H3,
        Tag::P,
        Tag::A,
        Tag::Button,
        Tag::Input,
        Tag::Details,
        Tag::Summary,
        Tag::Code,
        Tag::Span,
        Tag::H1,
        Tag::Ul,
        Tag::Li,
        Tag::Dl,
        Tag::Dt,
        Tag::Dd,
        Tag::Strong,
        Tag::Form,
        Tag::Pre,
        Tag::Textarea,
        Tag::Nav,
        Tag::Article,
        Tag::Img,
        Tag::Label,
        Tag::Aside,
        Tag::Ol,
        Tag::Table,
        Tag::Thead,
        Tag::Tbody,
        Tag::Tr,
        Tag::Th,
        Tag::Td,
        Tag::Progress,
        Tag::Meter,
        Tag::Time,
        Tag::Video,
    ];

    #[must_use]
    pub const fn code(self) -> u8 {
        self as u8
    }

    #[must_use]
    pub fn of(code: u8) -> Option<Tag> {
        Self::ALL.get(usize::from(code)).copied()
    }

    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Tag::Div => "div",
            Tag::Section => "section",
            Tag::H2 => "h2",
            Tag::H3 => "h3",
            Tag::P => "p",
            Tag::A => "a",
            Tag::Button => "button",
            Tag::Input => "input",
            Tag::Details => "details",
            Tag::Summary => "summary",
            Tag::Code => "code",
            Tag::Span => "span",
            Tag::H1 => "h1",
            Tag::Ul => "ul",
            Tag::Li => "li",
            Tag::Dl => "dl",
            Tag::Dt => "dt",
            Tag::Dd => "dd",
            Tag::Strong => "strong",
            Tag::Form => "form",
            Tag::Pre => "pre",
            Tag::Textarea => "textarea",
            Tag::Nav => "nav",
            Tag::Article => "article",
            Tag::Img => "img",
            Tag::Label => "label",
            Tag::Aside => "aside",
            Tag::Ol => "ol",
            Tag::Table => "table",
            Tag::Thead => "thead",
            Tag::Tbody => "tbody",
            Tag::Tr => "tr",
            Tag::Th => "th",
            Tag::Td => "td",
            Tag::Progress => "progress",
            Tag::Meter => "meter",
            Tag::Time => "time",
            Tag::Video => "video",
        }
    }
}

/// Closed: no handler (`onclick`) and no `style`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Attr {
    Class,
    /// `#…` inside the app, or `https:`/`http:`/`mailto:`, opened in a new tab with no handle
    /// back on this one; the painter drops any other.
    Href,
    Title,
    Role,
    AriaCurrent,
    EnterKeyHint,
    /// Which keyboard a phone opens.
    Inputmode,
    /// Set only when the view's own value moves, since a person opening a `details` does not.
    Open,
    Hidden,
    /// Takes the element and what is in it from a screen reader, the keyboard and every press at once, and leaves it
    /// drawn.
    Inert,
    Type,
    Placeholder,
    AriaLabel,
    Autocomplete,
    Autocapitalize,
    /// Safari's and iOS keyboards' correction of what is typed.
    Autocorrect,
    Spellcheck,
    Disabled,
    /// Set as the property, and only when the field holds another.
    Value,
    AriaPressed,
    /// `true`, `false` or `mixed`, on a `switch` or a `checkbox`.
    AriaChecked,
    AriaExpanded,
    /// Which option of a list is the chosen one.
    AriaSelected,
    /// A dialog that holds the keyboard.
    AriaModal,
    Rows,
    Accept,
    Multiple,
    /// A path on the box, or the painter drops it.
    Src,
    Alt,
    Loading,
    Maxlength,
    Min,
    Max,
    Step,
    Id,
    AriaControls,
    /// `true` on a field whose words the page refuses.
    AriaInvalid,
    /// The ids, space-separated, of what describes a field: its hint, and the refusal under it.
    AriaDescribedby,
    Tabindex,
    /// Set as the property, so a box a person ticked is drawn as the view says.
    Checked,
    /// The field a label names by its `id`.
    For,
    Required,
    Pattern,
    /// A control that is shown but does nothing now, which a screen reader says.
    AriaDisabled,
    /// The number a slider stands at, in words, which a screen reader says for it.
    AriaValuetext,
    /// `true` on a part whose content is still being written, written as `aria-busy` in the page. Never on a control:
    /// a control that waits is `components::button_waiting`, and a press that waits is the painter's mark.
    Unfinished,
    /// The browser's own controls on a film: play, seek, the whole screen.
    Controls,
    Autoplay,
    /// Set as the property, so a film the page made is silent and may start by itself.
    Muted,
    Loop,
    /// Plays where it stands on a phone, which else opens it over the whole screen.
    Playsinline,
    /// The picture a film shows before it starts: a path the page serves, or the painter drops it.
    Poster,
    /// The keys a button names as its own, written by [`El::shortcuts`] alone.
    AriaKeyshortcuts(Listed),
    Data(&'static str),
}

/// A mark that nothing outside this module can make.
#[doc(hidden)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Listed(());

impl Attr {
    #[must_use]
    pub fn name(self) -> String {
        match self {
            Attr::Class => "class".to_owned(),
            Attr::Href => "href".to_owned(),
            Attr::Title => "title".to_owned(),
            Attr::Role => "role".to_owned(),
            Attr::AriaCurrent => "aria-current".to_owned(),
            Attr::EnterKeyHint => "enterkeyhint".to_owned(),
            Attr::Inputmode => "inputmode".to_owned(),
            Attr::Open => "open".to_owned(),
            Attr::Hidden => "hidden".to_owned(),
            Attr::Inert => "inert".to_owned(),
            Attr::Type => "type".to_owned(),
            Attr::Placeholder => "placeholder".to_owned(),
            Attr::AriaLabel => "aria-label".to_owned(),
            Attr::Autocomplete => "autocomplete".to_owned(),
            Attr::Autocapitalize => "autocapitalize".to_owned(),
            Attr::Autocorrect => "autocorrect".to_owned(),
            Attr::Spellcheck => "spellcheck".to_owned(),
            Attr::Disabled => "disabled".to_owned(),
            Attr::Value => "value".to_owned(),
            Attr::AriaPressed => "aria-pressed".to_owned(),
            Attr::AriaChecked => "aria-checked".to_owned(),
            Attr::AriaExpanded => "aria-expanded".to_owned(),
            Attr::AriaSelected => "aria-selected".to_owned(),
            Attr::AriaModal => "aria-modal".to_owned(),
            Attr::Rows => "rows".to_owned(),
            Attr::Accept => "accept".to_owned(),
            Attr::Multiple => "multiple".to_owned(),
            Attr::Src => "src".to_owned(),
            Attr::Alt => "alt".to_owned(),
            Attr::Loading => "loading".to_owned(),
            Attr::Maxlength => "maxlength".to_owned(),
            Attr::Min => "min".to_owned(),
            Attr::Max => "max".to_owned(),
            Attr::Step => "step".to_owned(),
            Attr::Checked => "checked".to_owned(),
            Attr::Id => "id".to_owned(),
            Attr::AriaControls => "aria-controls".to_owned(),
            Attr::AriaInvalid => "aria-invalid".to_owned(),
            Attr::AriaDescribedby => "aria-describedby".to_owned(),
            Attr::Tabindex => "tabindex".to_owned(),
            Attr::For => "for".to_owned(),
            Attr::Required => "required".to_owned(),
            Attr::Pattern => "pattern".to_owned(),
            Attr::AriaDisabled => "aria-disabled".to_owned(),
            Attr::AriaValuetext => "aria-valuetext".to_owned(),
            Attr::Unfinished => "aria-busy".to_owned(),
            Attr::Controls => "controls".to_owned(),
            Attr::Autoplay => "autoplay".to_owned(),
            Attr::Muted => "muted".to_owned(),
            Attr::Loop => "loop".to_owned(),
            Attr::Playsinline => "playsinline".to_owned(),
            Attr::Poster => "poster".to_owned(),
            Attr::AriaKeyshortcuts(_) => "aria-keyshortcuts".to_owned(),
            Attr::Data(suffix) => format!("data-{suffix}"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum On {
    Click,
    /// Reports the field's value.
    Input,
    /// Performs nothing and reports no words.
    Submit,
    /// Reports `Key::print`; the key's own effect is kept when the handler answers none.
    Keydown,
    /// Reports `"1"` for open, `""` for closed.
    Toggle,
    /// Reports `Picked::print`.
    Files,
    /// A click inside on an element carrying `data-intent`, reported as that intent's words.
    Intent,
    /// A click, reported as its [`Moment`].
    Press,
    /// The finger or the key going down, reported as that [`Moment`].
    Down,
    /// A key pressed anywhere on the page, reported as `Struck::print`; the next element is asked when the handler answers
    /// none, and the browser has the key when none is left.
    Stroke,
    /// A finger on the element, reported as `Finger::print`.
    Fingers,
    /// The knob of an `input[type=range]`, reported as `Slid::print`.
    Slide,
}

impl On {
    /// In the order of their codes.
    pub const ALL: [On; 12] = [
        On::Click,
        On::Input,
        On::Submit,
        On::Keydown,
        On::Toggle,
        On::Files,
        On::Intent,
        On::Press,
        On::Down,
        On::Stroke,
        On::Fingers,
        On::Slide,
    ];

    #[must_use]
    pub const fn dom(self) -> &'static str {
        match self {
            On::Click => "click",
            On::Input => "input",
            On::Submit => "submit",
            On::Keydown => "keydown",
            On::Toggle => "toggle",
            On::Files => "change",
            On::Intent => "intent",
            On::Press => "press",
            On::Down => "down",
            On::Stroke => "stroke",
            On::Fingers => "fingers",
            On::Slide => "slide",
        }
    }

    #[must_use]
    pub const fn code(self) -> u8 {
        match self {
            On::Click => 0,
            On::Input => 1,
            On::Submit => 2,
            On::Keydown => 3,
            On::Toggle => 4,
            On::Files => 5,
            On::Intent => 6,
            On::Press => 7,
            On::Down => 8,
            On::Stroke => 9,
            On::Fingers => 10,
            On::Slide => 11,
        }
    }

    #[must_use]
    pub const fn of(code: u8) -> Option<On> {
        match code {
            0 => Some(On::Click),
            1 => Some(On::Input),
            2 => Some(On::Submit),
            3 => Some(On::Keydown),
            4 => Some(On::Toggle),
            5 => Some(On::Files),
            6 => Some(On::Intent),
            7 => Some(On::Press),
            8 => Some(On::Down),
            9 => Some(On::Stroke),
            10 => Some(On::Fingers),
            11 => Some(On::Slide),
            _ => None,
        }
    }
}

/// When a press with a time acts. Its time is the instant of the act.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum When {
    /// At the click, as any button: a finger that slides off takes it back. Its time is the click's: a finger leaving, Space
    /// coming up on a focused button, Enter going down.
    Release,
    /// As the finger comes down, for a control that is played: nothing takes it back, and a scroll that starts on it
    /// presses it. Each finger that lands presses.
    Down,
}

/// An instant: milliseconds since 1970 in UTC, as the browser's clock tells it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Moment(pub i64);

impl Moment {
    #[must_use]
    pub fn print(self) -> String {
        self.0.to_string()
    }

    #[must_use]
    pub fn read(words: &str) -> Option<Moment> {
        words.parse().ok().map(Moment)
    }
}

/// A handler as data.
#[derive(Debug, Clone)]
pub enum Listener<M> {
    Click(M),
    Submit(M),
    Input(Handler<String, M>),
    /// `None` leaves the key to the browser.
    Keydown(Handler<Key, Option<M>>),
    Toggle(Handler<bool, M>),
    Files(Handler<Vec<Picked>, M>),
    /// The intent a click inside it named makes this message.
    Intent(Handler<String, M>),
    /// A button's act with the instant at which it acts.
    Press(When, Handler<Moment, M>),
    /// `None` leaves the key to the next element that hears strokes, and then to the browser.
    Stroke(Handler<Struck, Option<M>>),
    /// Each finger that lands on the element, from its landing to its end. A control inside it keeps its own fingers.
    Fingers(Handler<Finger, M>),
    /// Each number a person moves a slider to, and the one they leave it at.
    Slide(Handler<Slid, M>),
}

/// What makes a message of an event: a value beside a function that holds nothing, so two can be compared. Every
/// handler a view writes is one, and a message's own constructor is often the function: `Handler::new(who, Msg::Write)`.
/// One that [`Handler::map`] or [`Node::map`] made is equal only to its own copies, since a mapping can hold anything.
pub struct Handler<A, B>(Rc<dyn Code<A, B>>);

trait Code<A, B> {
    fn call(&self, a: A) -> B;
    fn any(&self) -> &dyn Any;
    fn same(&self, other: &dyn Any) -> bool;
}

struct Given<D, A, B> {
    data: D,
    code: fn(D, A) -> B,
}

impl<D: Clone + Eq + 'static, A: 'static, B: 'static> Code<A, B> for Given<D, A, B> {
    fn call(&self, a: A) -> B {
        (self.code)(self.data.clone(), a)
    }

    fn any(&self) -> &dyn Any {
        self
    }

    fn same(&self, other: &dyn Any) -> bool {
        other.downcast_ref::<Self>().is_some_and(|other| {
            std::ptr::fn_addr_eq(self.code, other.code) && self.data == other.data
        })
    }
}

/// A handler under [`Node::map`].
struct Then<A, B, C> {
    first: Handler<A, B>,
    then: Rc<dyn Fn(B) -> C>,
}

impl<A: 'static, B: 'static, C: 'static> Code<A, C> for Then<A, B, C> {
    fn call(&self, a: A) -> C {
        (self.then)(self.first.call(a))
    }

    fn any(&self) -> &dyn Any {
        self
    }

    fn same(&self, other: &dyn Any) -> bool {
        other
            .downcast_ref::<Self>()
            .is_some_and(|other| Rc::ptr_eq(&self.then, &other.then) && self.first == other.first)
    }
}

impl<A: 'static, B: 'static> Handler<A, B> {
    #[must_use]
    pub fn new<D: Clone + Eq + 'static>(data: D, code: fn(D, A) -> B) -> Self {
        Handler(Rc::new(Given { data, code }))
    }

    /// `f` of what this one makes. Two are equal only as copies of one.
    #[must_use]
    pub fn map<C: 'static>(self, f: impl Fn(B) -> C + 'static) -> Handler<A, C> {
        self.then(Rc::new(f))
    }

    fn then<C: 'static>(self, then: Rc<dyn Fn(B) -> C>) -> Handler<A, C> {
        Handler(Rc::new(Then { first: self, then }))
    }
}

impl<A, B> Handler<A, B> {
    pub fn call(&self, a: A) -> B {
        self.0.call(a)
    }
}

impl<A, B> PartialEq for Handler<A, B> {
    fn eq(&self, other: &Self) -> bool {
        self.0.same(other.0.any())
    }
}

impl<A, B> Clone for Handler<A, B> {
    fn clone(&self) -> Self {
        Handler(Rc::clone(&self.0))
    }
}

impl<A, B> std::fmt::Debug for Handler<A, B> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Handler")
    }
}

impl<M: Clone> Listener<M> {
    /// The message this listener answers when its event comes with the host's `words`: a key's name for a key, a
    /// file list's print for files, a moment's print for a press with a time, and anything not empty for a box that is
    /// now ticked. `None` when the handler answers none, or `words` read as no key or no moment.
    pub fn answer(&self, words: String) -> Option<M> {
        match self {
            Listener::Click(m) | Listener::Submit(m) => Some(m.clone()),
            Listener::Input(f) | Listener::Intent(f) => Some(f.call(words)),
            Listener::Keydown(f) => Key::read(&words).and_then(|k| f.call(k)),
            Listener::Toggle(f) => Some(f.call(!words.is_empty())),
            Listener::Files(f) => Some(f.call(Picked::read(&words))),
            Listener::Press(_, f) => Moment::read(&words).map(|m| f.call(m)),
            Listener::Stroke(f) => Struck::read(&words).and_then(|s| f.call(s)),
            Listener::Fingers(f) => Finger::read(&words).map(|finger| f.call(finger)),
            Listener::Slide(f) => Slid::read(&words).map(|slid| f.call(slid)),
        }
    }
}

impl<M: 'static> Listener<M> {
    fn map<N: 'static>(self, f: &Rc<dyn Fn(M) -> N>) -> Listener<N> {
        let g = Rc::clone(f);
        match self {
            Listener::Click(m) => Listener::Click(f(m)),
            Listener::Submit(m) => Listener::Submit(f(m)),
            Listener::Input(h) => Listener::Input(h.then(g)),
            Listener::Keydown(h) => Listener::Keydown(h.map(move |m| m.map(&*g))),
            Listener::Stroke(h) => Listener::Stroke(h.map(move |m| m.map(&*g))),
            Listener::Toggle(h) => Listener::Toggle(h.then(g)),
            Listener::Files(h) => Listener::Files(h.then(g)),
            Listener::Intent(h) => Listener::Intent(h.then(g)),
            Listener::Press(when, h) => Listener::Press(when, h.then(g)),
            Listener::Fingers(h) => Listener::Fingers(h.then(g)),
            Listener::Slide(h) => Listener::Slide(h.then(g)),
        }
    }
}

impl<M: Clone + 'static> Node<M> {
    /// What every listener in the view answers to `words`, in the order they are drawn, lazy parts drawn: the
    /// events the view offers.
    #[must_use]
    pub fn answers(&self, words: &str) -> Vec<M> {
        let mut all = Vec::new();
        self.elements(&mut |_, e| {
            all.extend(e.on.iter().filter_map(|l| l.answer(words.to_owned())));
        });
        all
    }
}

/// One step down the tree: the tag of an element and its place among its parent's kids.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Step {
    pub tag: Tag,
    pub index: usize,
}

/// Where an element stands in a view: the steps from the root.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Place(pub Vec<Step>);

impl std::fmt::Display for Place {
    /// `div:0 > ul:2 > li:1 > button:0`
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for (n, step) in self.0.iter().enumerate() {
            if n > 0 {
                f.write_str(" > ")?;
            }
            write!(f, "{}:{}", step.tag.name(), step.index)?;
        }
        Ok(())
    }
}

impl<M> Node<M> {
    /// Each element, parents before kids and kids in order, lazy parts drawn, with its place: the one walk of a
    /// view that laws and tests share.
    pub fn elements(&self, f: &mut dyn FnMut(&Place, &Element<M>)) {
        self.walk(&mut Place::default(), 0, f);
    }

    fn walk(&self, at: &mut Place, index: usize, f: &mut dyn FnMut(&Place, &Element<M>)) {
        match self {
            Node::Element(e) => {
                at.0.push(Step { tag: e.tag, index });
                f(at, e);
                for (n, kid) in e.kids.nodes().enumerate() {
                    kid.walk(at, n, f);
                }
                at.0.pop();
            }
            Node::Lazy(l) => l.draw().walk(at, index, f),
            Node::Text(..) | Node::Foreign(..) | Node::Block(..) => {}
        }
    }

    /// The words under the node, in order.
    #[must_use]
    pub fn words(&self) -> String {
        match self {
            Node::Text((), words) => words.clone(),
            Node::Element(e) => e.kids.nodes().map(Node::words).collect(),
            Node::Lazy(l) => l.draw().words(),
            Node::Foreign(..) | Node::Block(..) => String::new(),
        }
    }
}

impl<M: 'static> Node<M> {
    /// Elm's `Html.map`; a lazy part inside is drawn now, since its hash does not name `f`.
    #[must_use]
    pub fn map<N: 'static>(self, f: impl Fn(M) -> N + 'static) -> Node<N> {
        self.mapped(&(Rc::new(f) as Rc<dyn Fn(M) -> N>))
    }

    fn mapped<N: 'static>(self, f: &Rc<dyn Fn(M) -> N>) -> Node<N> {
        match self {
            Node::Text((), t) => Node::Text((), t),
            Node::Foreign((), x) => Node::Foreign((), x),
            Node::Block((), b) => Node::Block((), b),
            Node::Lazy(l) => l.draw().mapped(f),
            Node::Element(e) => {
                let Element {
                    id: (),
                    tag,
                    attrs,
                    on,
                    kids,
                } = *e;
                Node::Element(Box::new(Element {
                    id: (),
                    tag,
                    attrs,
                    on: on.into_iter().map(|l| l.map(f)).collect(),
                    kids: kids.map(|n| n.mapped(f)),
                }))
            }
        }
    }
}

/// Carries the field's words when the key went down: a field a script filled hears no input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Key {
    /// As `KeyboardEvent.key` spells it.
    pub name: String,
    pub ctrl: bool,
    pub meta: bool,
    pub shift: bool,
    pub words: String,
}

impl Key {
    /// `0`/`1` for each of ctrl, meta and shift, the name, a NUL (which no key's name holds), then
    /// the field's words.
    #[must_use]
    pub fn print(&self) -> String {
        let bit = |b: bool| if b { '1' } else { '0' };
        format!(
            "{}{}{}{}\0{}",
            bit(self.ctrl),
            bit(self.meta),
            bit(self.shift),
            self.name,
            self.words
        )
    }

    #[must_use]
    pub fn read(words: &str) -> Option<Key> {
        let mut bits = words.chars();
        let mut bit = || match bits.next() {
            Some('1') => Some(true),
            Some('0') => Some(false),
            _ => None,
        };
        let (ctrl, meta, shift) = (bit()?, bit()?, bit()?);
        let (name, field) = words.get(3..)?.split_once('\0')?;
        Some(Key {
            name: name.to_owned(),
            ctrl,
            meta,
            shift,
            words: field.to_owned(),
        })
    }
}

/// A photo is redrawn as a JPEG (its metadata gone); any other file is its own bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picked {
    pub media: String,
    pub base64: String,
    pub name: String,
}

impl Picked {
    /// One line per file, `media`, `base64` and `name` split by tabs: no media type or base64
    /// holds a tab, and the name is the rest of its line.
    #[must_use]
    pub fn print(files: &[Picked]) -> String {
        files
            .iter()
            .map(|f| {
                format!(
                    "{}\t{}\t{}",
                    f.media,
                    f.base64,
                    f.name.replace(['\n', '\r'], " ")
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[must_use]
    pub fn read(words: &str) -> Vec<Picked> {
        words
            .lines()
            .filter_map(|line| {
                let mut parts = line.splitn(3, '\t');
                Some(Picked {
                    media: parts.next()?.to_owned(),
                    base64: parts.next()?.to_owned(),
                    name: parts.next()?.to_owned(),
                })
            })
            .collect()
    }
}

impl<M> Listener<M> {
    #[must_use]
    pub const fn on(&self) -> On {
        match self {
            Listener::Click(_) => On::Click,
            Listener::Submit(_) => On::Submit,
            Listener::Input(_) => On::Input,
            Listener::Keydown(_) => On::Keydown,
            Listener::Toggle(_) => On::Toggle,
            Listener::Files(_) => On::Files,
            Listener::Intent(_) => On::Intent,
            Listener::Press(When::Release, _) => On::Press,
            Listener::Press(When::Down, _) => On::Down,
            Listener::Stroke(_) => On::Stroke,
            Listener::Fingers(_) => On::Fingers,
            Listener::Slide(_) => On::Slide,
        }
    }

    /// Whether this is what a button does, of which an element has one.
    const fn is_act(&self) -> bool {
        matches!(self.on(), On::Click | On::Press | On::Down)
    }
}

/// A part another painter draws from `props` alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Foreign {
    pub kind: &'static str,
    pub key: String,
    pub props: String,
}

/// The painter places the host's HTML for `key` through the host's one door from a string to
/// markup, showing `fallback` as text until it is held. The view never holds the HTML.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    /// Its template's name and its value's.
    pub key: String,
    pub fallback: String,
}

/// Redrawn only when `hash` differs from the part drawn at its place (Elm's `Html.Lazy`).
pub struct Lazy<M> {
    pub hash: u64,
    draw: Rc<dyn Fn() -> Node<M>>,
    drawn: Rc<OnceCell<Node<M>>>,
}

impl<M> Lazy<M> {
    #[must_use]
    pub fn draw(&self) -> Node<M> {
        (self.draw)()
    }

    /// The part to look into, drawn once for this lazy part and every clone of it.
    pub(crate) fn drawn(&self) -> &Node<M> {
        self.drawn.get_or_init(|| self.draw())
    }
}

impl<M> Clone for Lazy<M> {
    fn clone(&self) -> Self {
        Self {
            hash: self.hash,
            draw: Rc::clone(&self.draw),
            drawn: Rc::clone(&self.drawn),
        }
    }
}

impl<M> std::fmt::Debug for Lazy<M> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Lazy({:016x})", self.hash)
    }
}

/// The painter keeps each lazy part as it drew it, so a painted tree holds none.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(feature = "host", derive(serde::Serialize))]
pub enum Never {}

/// No input makes a `Never`, so a program whose acts and effects are `Never` refuses any a host sends.
#[cfg(feature = "host")]
impl prodrome_json::FromJson for Never {
    fn read(_: prodrome_json::At<'_>) -> Result<Self, prodrome_json::Refused> {
        Err(prodrome_json::Refused::message(
            &"this program takes no input of its own" as &dyn std::fmt::Display,
        ))
    }
}

#[cfg(feature = "host")]
impl crate::Frontier for Never {
    fn at(&self) -> crate::ReadAt {
        match *self {}
    }
}

#[cfg(feature = "host")]
impl crate::Answerable for Never {
    fn answerer(&self) -> Option<crate::Answerer> {
        match *self {}
    }
}

#[cfg(feature = "host")]
impl crate::Kinded for Never {
    fn kind(&self) -> &'static str {
        match *self {}
    }
}

/// `draw` is a plain `fn`, so it reads nothing but `a`, and the hash of the two names the part.
pub fn lazy<M: 'static, A: Hash + 'static>(draw: fn(&A) -> Node<M>, a: A) -> Node<M> {
    let mut h = DefaultHasher::new();
    (draw as usize).hash(&mut h);
    a.hash(&mut h);
    Node::Lazy(Lazy {
        hash: h.finish(),
        draw: Rc::new(move || draw(&a)),
        drawn: Rc::default(),
    })
}

/// A value hashed once, where it is read, so a [`lazy`] part over it hashes one number on each
/// step instead of the whole value. Two values with one print are drawn alike, as two values
/// with one hash are for any lazy part.
#[derive(Debug)]
pub struct Printed<T> {
    print: u64,
    value: Rc<T>,
}

impl<T: Hash> Printed<T> {
    pub fn new(value: T) -> Self {
        let mut h = DefaultHasher::new();
        value.hash(&mut h);
        Self {
            print: h.finish(),
            value: Rc::new(value),
        }
    }
}

impl<T> Clone for Printed<T> {
    fn clone(&self) -> Self {
        Self {
            print: self.print,
            value: Rc::clone(&self.value),
        }
    }
}

impl<T> Hash for Printed<T> {
    fn hash<H: Hasher>(&self, h: &mut H) {
        self.print.hash(h);
    }
}

impl<T> std::ops::Deref for Printed<T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.value
    }
}

#[derive(Debug, Clone)]
pub struct Element<M, I = (), L = Lazy<M>> {
    pub id: I,
    pub tag: Tag,
    /// Each name once (the builder keeps the last).
    pub attrs: Vec<(Attr, String)>,
    /// Each event once (the builder keeps the last).
    pub on: Vec<Listener<M>>,
    pub kids: Kids<M, I, L>,
}

/// By key, a node (and its focus and scroll) is kept when its siblings come, go or move.
#[derive(Debug, Clone)]
pub enum Kids<M, I = (), L = Lazy<M>> {
    Plain(Vec<Node<M, I, L>>),
    Keyed(Keying, Run<Node<M, I, L>>),
}

/// What keyed kids are to the element that holds them. The diff keeps nodes by key whichever it is; only rows are
/// asked about before news may show ([`crate::still`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Keying {
    /// The items of a list.
    Rows,
    /// The parts of a layout, each with a name, as a box to write in under a list.
    Named,
}

impl<M, I, L> Kids<M, I, L> {
    /// Each node mapped, every keyed node keeping its key.
    pub fn map<N, J, K>(self, f: impl FnMut(Node<M, I, L>) -> Node<N, J, K>) -> Kids<N, J, K> {
        match self {
            Kids::Plain(xs) => Kids::Plain(xs.into_iter().map(f).collect()),
            Kids::Keyed(keying, run) => Kids::Keyed(keying, run.map(f)),
        }
    }

    /// Every node, in order.
    pub fn nodes(&self) -> impl Iterator<Item = &Node<M, I, L>> {
        let (plain, keyed) = match self {
            Kids::Plain(xs) => (xs.as_slice(), None),
            Kids::Keyed(_, run) => (&[][..], Some(run)),
        };
        plain.iter().chain(
            keyed
                .into_iter()
                .flat_map(|run| run.0.iter().map(|(_, n)| n)),
        )
    }
}

/// Keyed nodes in order, each key once ([`Run::new`] keeps the first), as the painter's diff
/// matches them by key.
#[derive(Debug, Clone)]
pub struct Run<N>(pub(crate) Vec<(String, N)>);

impl<N> Run<N> {
    /// The keys, in order.
    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.0.iter().map(|(k, _)| k.as_str())
    }

    pub fn new(nodes: impl IntoIterator<Item = (String, N)>) -> Self {
        let mut seen = BTreeSet::new();
        Run(nodes
            .into_iter()
            .filter(|(k, _)| seen.insert(k.clone()))
            .collect())
    }

    #[must_use]
    pub fn map<O>(self, mut f: impl FnMut(N) -> O) -> Run<O> {
        Run(self.0.into_iter().map(|(k, n)| (k, f(n))).collect())
    }
}

#[derive(Debug, Clone)]
pub enum Node<M, I = (), L = Lazy<M>> {
    /// Set as text, never parsed.
    Text(I, String),
    Element(Box<Element<M, I, L>>),
    Foreign(I, Foreign),
    Block(I, Block),
    Lazy(L),
}

pub fn text<M>(s: impl Into<String>) -> Node<M> {
    Node::Text((), s.into())
}

/// One place among its siblings, held whether `node` is there or not: absent, it is an empty
/// text, which the DOM neither draws nor counts for `:empty`. An absent `Option` child takes no
/// place, so the siblings after it move when it comes or goes and the diff draws them anew; a
/// caller asks for a slot where that would lose what only the DOM holds, such as a field's words.
#[must_use]
pub fn slot<M>(node: Option<Node<M>>) -> Node<M> {
    node.unwrap_or_else(|| text(""))
}

pub fn foreign<M>(kind: &'static str, key: impl Into<String>, props: impl Into<String>) -> Node<M> {
    Node::Foreign(
        (),
        Foreign {
            kind,
            key: key.into(),
            props: props.into(),
        },
    )
}

pub fn block<M>(key: impl Into<String>, fallback: impl Into<String>) -> Node<M> {
    Node::Block(
        (),
        Block {
            key: key.into(),
            fallback: fallback.into(),
        },
    )
}

#[must_use]
pub fn el<M>(tag: Tag) -> El<M> {
    El::new(PAGE, tag)
}

#[derive(Debug)]
pub struct El<M> {
    names: Names,
    element: Element<M>,
}

/// Words, or a bool for a present-or-absent attribute (`disabled`), whose `false` leaves it out.
pub trait AttrValue {
    fn text(self) -> Option<String>;
}

impl AttrValue for &str {
    fn text(self) -> Option<String> {
        Some(self.to_owned())
    }
}

impl AttrValue for String {
    fn text(self) -> Option<String> {
        Some(self)
    }
}

impl AttrValue for &String {
    fn text(self) -> Option<String> {
        Some(self.clone())
    }
}

impl<V: AttrValue> AttrValue for Option<V> {
    fn text(self) -> Option<String> {
        self.and_then(AttrValue::text)
    }
}

impl AttrValue for bool {
    fn text(self) -> Option<String> {
        self.then(String::new)
    }
}

pub trait Child<M> {
    fn add_to(self, to: &mut Vec<Node<M>>);
}

impl<M> Child<M> for Node<M> {
    fn add_to(self, to: &mut Vec<Node<M>>) {
        to.push(self);
    }
}

impl<M> Child<M> for &str {
    fn add_to(self, to: &mut Vec<Node<M>>) {
        to.push(text(self));
    }
}

impl<M> Child<M> for String {
    fn add_to(self, to: &mut Vec<Node<M>>) {
        to.push(text(self));
    }
}

impl<M, C: Child<M>> Child<M> for Option<C> {
    fn add_to(self, to: &mut Vec<Node<M>>) {
        if let Some(c) = self {
            c.add_to(to);
        }
    }
}

impl<M, C: Child<M>> Child<M> for Vec<C> {
    fn add_to(self, to: &mut Vec<Node<M>>) {
        for c in self {
            c.add_to(to);
        }
    }
}

impl<M: 'static> El<M> {
    // Each listener below makes its message as `f` of `data` and what its event says, as `Handler::new` does.

    #[must_use]
    pub fn input<D: Clone + Eq + 'static>(self, data: D, f: fn(D, String) -> M) -> Self {
        self.on(Listener::Input(Handler::new(data, f)))
    }

    #[must_use]
    pub fn keydown<D: Clone + Eq + 'static>(self, data: D, f: fn(D, Key) -> Option<M>) -> Self {
        self.on(Listener::Keydown(Handler::new(data, f)))
    }

    #[must_use]
    pub fn toggle<D: Clone + Eq + 'static>(self, data: D, f: fn(D, bool) -> M) -> Self {
        self.on(Listener::Toggle(Handler::new(data, f)))
    }

    #[must_use]
    pub fn files<D: Clone + Eq + 'static>(self, data: D, f: fn(D, Vec<Picked>) -> M) -> Self {
        self.on(Listener::Files(Handler::new(data, f)))
    }

    /// Hears each key pressed on the page that no field and no focused control keeps for itself. A chord with Control or
    /// an Apple keyboard's Command is heard in a field too, and so is an Escape that the field did not take. The elements
    /// the focus is in are asked first, from the inside out, and then the others in their order.
    #[must_use]
    pub fn strokes(self, f: impl Fn(Struck) -> Option<M> + 'static) -> Self {
        self.on(Listener::Stroke(Handler::new((), |(), s| s).map(f)))
    }

    /// Hears each finger that lands on the element, until it ends, also when the element has left the page by then.
    #[must_use]
    pub fn fingers<D: Clone + Eq + 'static>(self, data: D, f: fn(D, Finger) -> M) -> Self {
        self.on(Listener::Fingers(Handler::new(data, f)))
    }

    /// A click on an intent inside it sends `f` of the intent's words.
    #[must_use]
    pub fn intent<D: Clone + Eq + 'static>(self, data: D, f: fn(D, String) -> M) -> Self {
        self.on(Listener::Intent(Handler::new(data, f)))
    }
}

impl<M> El<M> {
    pub(crate) fn new(names: Names, tag: Tag) -> Self {
        El {
            names,
            element: Element {
                id: (),
                tag,
                attrs: Vec::new(),
                on: Vec::new(),
                kids: Kids::Plain(Vec::new()),
            },
        }
    }

    #[must_use]
    pub fn set(mut self, a: Attr, value: impl AttrValue) -> Self {
        self.element.attrs.retain(|(b, _)| *b != a);
        if let Some(v) = value.text() {
            let v = if a == Attr::Class {
                self.names.of(&v)
            } else {
                v
            };
            self.element.attrs.push((a, v));
        }
        self
    }

    #[must_use]
    pub fn on(mut self, l: Listener<M>) -> Self {
        self.element
            .on
            .retain(|m| m.on() != l.on() && !(m.is_act() && l.is_act()));
        self.element.on.push(l);
        self
    }

    /// The element's act, told the instant at which it acts, as `when` says. It takes the place of a `click`.
    #[must_use]
    pub fn press<D: Clone + Eq + 'static>(self, when: When, data: D, f: fn(D, Moment) -> M) -> Self
    where
        M: 'static,
    {
        self.on(Listener::Press(when, Handler::new(data, f)))
    }

    /// Tells a screen reader the keys that do what this button does. [`El::strokes`] is what hears them.
    #[must_use]
    pub fn shortcuts(self, keys: &[Stroke]) -> Self {
        let said: Vec<String> = keys.iter().map(|k| k.aria()).collect();
        let value = (!said.is_empty()).then(|| said.join(" "));
        self.set(Attr::AriaKeyshortcuts(Listed(())), value)
    }

    #[must_use]
    pub fn click(self, m: M) -> Self {
        self.on(Listener::Click(m))
    }

    #[must_use]
    pub fn submit(self, m: M) -> Self {
        self.on(Listener::Submit(m))
    }

    #[must_use]
    pub fn child(mut self, c: impl Child<M>) -> Self {
        let mut had = match self.element.kids {
            Kids::Plain(had) => had,
            Kids::Keyed(..) => Vec::new(),
        };
        c.add_to(&mut had);
        self.element.kids = Kids::Plain(had);
        self
    }

    /// The items of a list. A key given twice keeps its first node.
    #[must_use]
    pub fn rows(self, xs: impl IntoIterator<Item = (String, Node<M>)>) -> Self {
        self.keyed(Keying::Rows, xs)
    }

    /// The parts of a layout by name, which are not rows. A key given twice keeps its first node.
    #[must_use]
    pub fn named(self, xs: impl IntoIterator<Item = (String, Node<M>)>) -> Self {
        self.keyed(Keying::Named, xs)
    }

    fn keyed(mut self, keying: Keying, xs: impl IntoIterator<Item = (String, Node<M>)>) -> Self {
        self.element.kids = Kids::Keyed(keying, Run::new(xs));
        self
    }

    #[must_use]
    pub fn node(self) -> Node<M> {
        Node::Element(Box::new(self.element))
    }
}

/// An element as data, expanding to `el` and `El`'s methods only:
///
/// ```text
/// view!{ Section "line" {Data("key") => k} @click(Msg::Open) [ view!{ H3 [label] }, detail ] }
/// view!{ Div "rows" => rows.iter().map(|r| (r.key.clone(), row(r))) }
/// ```
#[macro_export]
macro_rules! view {
    ($($element:tt)*) => { $crate::element!($crate::node::el; $($element)*) };
}

/// `partnames::view!`, which a crate of parts writes with.
#[doc(hidden)]
#[macro_export]
macro_rules! part_view {
    ($($element:tt)*) => { $crate::element!($crate::part::el; $($element)*) };
}

#[doc(hidden)]
#[macro_export]
macro_rules! element {
    ($el:path; $tag:ident $($class:literal)? $({ $($a:expr => $v:expr),* $(,)? })? $(@ $ev:ident ($($l:expr),+))* => $rows:expr) => {
        $el($crate::Tag::$tag)
            $(.set($crate::Attr::Class, $class))? $($(.set($a, $v))*)? $(.$ev($($l),+))* .rows($rows) .node()
    };
    ($el:path; $tag:ident $($class:literal)? $({ $($a:expr => $v:expr),* $(,)? })? $(@ $ev:ident ($($l:expr),+))* $([ $($kid:expr),* $(,)? ])?) => {
        $el($crate::Tag::$tag)
            $(.set($crate::Attr::Class, $class))? $($(.set($a, $v))*)? $(.$ev($($l),+))* $($(.child($kid))*)? .node()
    };
}
