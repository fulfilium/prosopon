//! What can be done on a page, said once: [`Offers`]. The keys that are heard, the buttons, the line of keys and the
//! sheet for `?` are read from it. See "What can be done here" in the README.

use partnames::Attr::{self, AriaDisabled, Class};
use partnames::node::Never;
use partnames::node::{El, Handler, Listener, el, slot};
use partnames::{Beat, Moment, Node, Stroke, Struck, Tag, When, view};

use crate::button::Tone;
use crate::catalogue::Catalogued;
use crate::go::Go;
use crate::inset::Inset;
use crate::layers::{LayerId, Opener};
use crate::layout::{column, rows};
use crate::sentence::{Telling, sentence};
use crate::sheet::{Edge, Sheet};
use crate::toggle::{Role, Switch, toggle};
use crate::{Fold, Shows};

/// The words and the keys of an action. A constant: the same action has the same keys on every page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Verb {
    says: &'static str,
    keys: &'static [Stroke],
    held: Held,
}

/// What a key that is held does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Held {
    ActsOnce,
    GoesOn,
}

impl Verb {
    pub const NEXT: Verb = Verb::new("Next", &[Stroke::Char('j'), Stroke::Down]).repeating();
    pub const PREVIOUS: Verb = Verb::new("Previous", &[Stroke::Char('k'), Stroke::Up]).repeating();
    pub const OPEN: Verb = Verb::new("Open", &[Stroke::Enter, Stroke::Char('l')]);
    pub const BACK: Verb = Verb::new("Back", &[Stroke::Char('h')]);
    pub const UP: Verb = Verb::new("Up", &[Stroke::Left]);
    pub const TAKE_OUT: Verb = Verb::new("Take out", &[Stroke::Char('o')]);
    pub const FILL: Verb = Verb::new("Fill", &[Stroke::Char('z')]);
    pub const SHOW_BESIDE: Verb = Verb::new("Show more", &[Stroke::Char('z')]);
    pub const CLOSE: Verb = Verb::new("Close", &[Stroke::Escape]);
    pub const NEW: Verb = Verb::new("New", &[Stroke::Char('n')]);
    pub const SEARCH: Verb = Verb::new("Search", &[Stroke::Char('/')]);
    pub const UNDO: Verb = Verb::new("Undo", &[Stroke::Char('u')]);
    pub const REDO: Verb = Verb::new("Redo", &[Stroke::Char('U')]);
    pub const COMMANDS: Verb = Verb::new("All commands", &[Stroke::Ctrl('k')]);
    // F1 is no letter, so it opens the sheet of keys also while single letters are off.
    pub const HELP: Verb = Verb::new("Keys", &[Stroke::Char('?'), Stroke::F1]);

    pub(crate) const fn says(self) -> &'static str {
        self.says
    }

    #[must_use]
    pub const fn new(says: &'static str, keys: &'static [Stroke]) -> Self {
        Self {
            says,
            keys,
            held: Held::ActsOnce,
        }
    }

    /// The same, done again and again while its key is held.
    #[must_use]
    pub const fn repeating(self) -> Self {
        Self {
            held: Held::GoesOn,
            ..self
        }
    }
}

/// Whether an action can be done now. `At` is what the host tells of the instant of a press: a page has the browser's
/// [`Moment`], and a program that is told none has `()`.
#[derive(Clone, Debug)]
pub enum Can<M, At = Moment> {
    /// It can, and this makes its message of the instant of the press.
    Now(Handler<At, M>),
    /// It cannot, in words that a person reads.
    Not(String),
    /// A second key says which.
    Then(Offers<M, At>),
}

impl<M: Clone + 'static, At: 'static> Can<M, At> {
    #[must_use]
    pub fn now(m: M) -> Self {
        Can::Now(always(m))
    }
}

/// Makes `m`, whatever the instant.
fn always<At: 'static, M: Clone + 'static>(m: M) -> Handler<At, M> {
    Handler::new((), |(), at| at).map(move |_: At| m.clone())
}

impl<M, At> Can<M, At> {
    #[must_use]
    pub fn not(why: impl Into<String>) -> Self {
        Can::Not(why.into())
    }
}

impl<M: Clone + 'static, At: 'static> From<Result<M, String>> for Can<M, At> {
    fn from(can: Result<M, String>) -> Self {
        can.map_or_else(Can::Not, Can::now)
    }
}

impl<M, At> From<Offers<M, At>> for Can<M, At> {
    fn from(then: Offers<M, At>) -> Self {
        Can::Then(then)
    }
}

#[derive(Clone, Debug)]
struct Offer<M, At = Moment> {
    verb: Verb,
    /// The keys of `verb` that no nearer action has.
    keys: Vec<Stroke>,
    can: Can<M, At>,
}

/// What can be done here, the nearest first. A key stands at one action of it at most. [`offers!`](crate::offers!)
/// writes one.
///
/// A list means what each key does: [`Offers::answer`] reads it. A page's [`Keys`] reads it the same way, and adds
/// what only a page has: a second key that is waited for, a key that is held, the sheet, and single letters turned off.
#[derive(Clone, Debug)]
pub struct Offers<M, At = Moment>(Vec<Offer<M, At>>);

/// One action as a palette, a menu or the sheet of keys shows it.
#[derive(Debug)]
pub struct Row<'a, M, At = Moment> {
    /// Its words, after those of the action that its first key stands at: "Go to Inbox".
    pub words: String,
    /// Each way to press it: one key, or the keys to press one after another.
    pub keys: Vec<Vec<Stroke>>,
    /// What makes its message, or why it cannot be done now.
    pub can: Result<&'a Handler<At, M>, &'a str>,
}

impl<M, At> Default for Offers<M, At> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<M, At> Offers<M, At> {
    /// What [`offers!`](crate::offers!) calls once it has checked the keys.
    #[doc(hidden)]
    #[must_use]
    pub fn checked(offers: Vec<(Verb, Can<M, At>)>) -> Self {
        let offer = |(verb, can): (Verb, _)| Offer {
            verb,
            keys: verb.keys.to_vec(),
            can,
        };
        Self(offers.into_iter().map(offer).collect())
    }

    /// These, and those of `outer` that are not here already. A key that both have is this list's, with all that follows
    /// it; the action of `outer` keeps its place in the sheet without that key.
    #[must_use]
    pub fn then(mut self, outer: Self) -> Self {
        for mut offer in outer.0 {
            if self.at(offer.verb).is_none() {
                offer.keys.retain(|&key| self.answer(key).is_none());
                self.0.push(offer);
            }
        }
        self
    }

    fn at(&self, verb: Verb) -> Option<&Offer<M, At>> {
        self.0.iter().find(|offer| offer.verb == verb)
    }

    /// The action that `key` stands at, and whether it can be done now, or the list that a next key chooses from;
    /// `None` where nothing answers this key. It is the whole meaning of a list to a program that hears keys itself:
    /// it makes no page, keeps nothing between keys, and asks the list of a [`Can::Then`] for the next one. A chord that
    /// the second list lacks is no second key: a page asks the first list for it.
    ///
    /// ```
    /// use components::{Can, Offers, Verb, offers};
    /// use viewtree::Stroke::{Char, Escape};
    ///
    /// let keys: Offers<&str, ()> = offers![Verb::CLOSE => Can::now("quit"), Verb::UNDO => Can::not("Nothing to undo")];
    /// match keys.answer(Escape) {
    ///     Some((_, Can::Now(does))) => assert_eq!(does.call(()), "quit"),
    ///     other => panic!("{other:?}"),
    /// }
    /// assert!(matches!(keys.answer(Char('u')), Some((Verb::UNDO, Can::Not(_)))));
    /// assert!(keys.answer(Char('x')).is_none());
    /// ```
    #[must_use]
    pub fn answer(&self, key: Stroke) -> Option<(Verb, &Can<M, At>)> {
        let offer = self.0.iter().find(|offer| offer.keys.contains(&key))?;
        Some((offer.verb, &offer.can))
    }

    /// The same actions without these keys, which the page leaves to the browser: the arrows of a page that they scroll.
    #[must_use]
    pub fn without(mut self, keys: &[Stroke]) -> Self {
        for offer in &mut self.0 {
            offer.keys.retain(|key| !keys.contains(key));
        }
        self
    }

    /// Without the keys that are one letter, digit or sign, when `letters` is off. A key that follows another stays.
    fn heeding(mut self, letters: Switch) -> Self {
        if letters == Switch::Off {
            for offer in &mut self.0 {
                offer
                    .keys
                    .retain(|key| !matches!(key, Stroke::Char(c) if *c != ' '));
            }
        }
        self
    }

    fn rows(&self) -> Vec<Row<'_, M, At>> {
        self.0.iter().flat_map(Offer::rows).collect()
    }
}

impl<M, At> Offer<M, At> {
    fn rows(&self) -> Vec<Row<'_, M, At>> {
        let row = |can| Row {
            words: self.verb.says.to_owned(),
            keys: self.keys.iter().map(|&key| vec![key]).collect(),
            can,
        };
        match &self.can {
            Can::Now(does) => vec![row(Ok(does))],
            Can::Not(why) => vec![row(Err(why.as_str()))],
            Can::Then(offers) => {
                let mut rows = offers.rows();
                for row in &mut rows {
                    row.words = format!("{} {}", self.verb.says, row.words);
                    row.keys = self
                        .keys
                        .iter()
                        .flat_map(|&key| {
                            row.keys
                                .iter()
                                .map(move |rest| [&[key], &rest[..]].concat())
                        })
                        .collect();
                }
                rows
            }
        }
    }
}

impl<M: 'static, At: 'static> Offers<M, At> {
    /// The same actions, each message told as `f` of it: a part's list in the page around the part.
    #[must_use]
    pub fn map<N: 'static>(self, f: impl Fn(M) -> N + Clone + 'static) -> Offers<N, At> {
        self.told(&[], move |_, m| f(m))
    }

    /// [`Offers::map`] with the place of each action, in a list that `path` leads to.
    fn told<N: 'static>(
        self,
        path: &[Verb],
        f: impl Fn(&[Verb], M) -> N + Clone + 'static,
    ) -> Offers<N, At> {
        let offer = |offer: Offer<M, At>| {
            let to = [path, &[offer.verb]].concat();
            let f = f.clone();
            Offer {
                verb: offer.verb,
                keys: offer.keys,
                can: match offer.can {
                    Can::Now(does) => Can::Now(does.map(move |m| f(&to, m))),
                    Can::Not(why) => Can::Not(why),
                    Can::Then(offers) => Can::Then(offers.told(&to, f)),
                },
            }
        };
        Offers(self.0.into_iter().map(offer).collect())
    }
}

/// Writes [`Offers`]. Each [`Verb`](crate::Verb) stands with its [`Can`](crate::Can), a `Result` of a message or why not, or
/// the list that its second key chooses from.
///
/// ```
/// use components::{Can, Offers, Verb, offers};
/// use viewtree::Stroke::Char;
/// const GO_TO: Verb = Verb::new("Go to", &[Char('g')]);
/// const INBOX: Verb = Verb::new("Inbox", &[Char('i')]);
/// let here: Offers<&str> = offers![Verb::NEXT => Can::now("next"), GO_TO => offers![INBOX => Can::now("inbox")]];
/// ```
///
/// One key at two actions does not compile, and neither does a key that no keyboard sends in that form:
///
/// ```compile_fail
/// use components::{Can, Offers, Verb, offers};
/// use viewtree::Stroke::Char;
/// const JUMP: Verb = Verb::new("Jump", &[Char('j')]);
/// let twice: Offers<u32> = offers![Verb::NEXT => Can::now(1), JUMP => Can::now(2)];
/// ```
///
/// ```compile_fail
/// use components::{Can, Offers, Verb, offers};
/// use viewtree::Stroke::Ctrl;
/// const KEEP: Verb = Verb::new("Keep", &[Ctrl('S')]); // `Ctrl('s')`
/// let capital: Offers<u32> = offers![KEEP => Can::now(1)];
/// ```
#[macro_export]
macro_rules! offers {
    ($($verb:expr => $can:expr),* $(,)?) => {{
        const _: () = $crate::offers::check(&[$($verb),*]);
        $crate::Offers::checked(vec![$(($verb, $crate::Can::from($can))),*])
    }};
}

/// Stops the compiler at a list with one key or one action twice, or with a key that no keyboard sends.
#[doc(hidden)]
pub const fn check(verbs: &[Verb]) {
    let mut n = 0;
    while n < verbs.len() {
        let keys = verbs[n].keys;
        let mut k = 0;
        while k < keys.len() {
            assert!(
                sent(keys[k]),
                "no keyboard sends this key: a letter with Ctrl is a small one, and Tab, Enter and Escape are no characters"
            );
            // The keys after this one, of this action and of those after it.
            let (mut m, mut from) = (n, k + 1);
            while m < verbs.len() {
                while from < verbs[m].keys.len() {
                    assert!(
                        !same(keys[k], verbs[m].keys[from]),
                        "one key stands at two actions of this list"
                    );
                    from += 1;
                }
                (m, from) = (m + 1, 0);
            }
            k += 1;
        }
        let mut m = n + 1;
        while m < verbs.len() {
            assert!(
                !says_same(verbs[n].says.as_bytes(), verbs[m].says.as_bytes()),
                "two actions of this list have the same words"
            );
            m += 1;
        }
        n += 1;
    }
}

const fn sent(key: Stroke) -> bool {
    match key {
        Stroke::Char(c) => c as u32 >= 0x20 && c as u32 != 0x7f,
        Stroke::Ctrl(c) => c as u32 > 0x20 && c as u32 != 0x7f && !c.is_ascii_uppercase(),
        _ => true,
    }
}

const fn same(a: Stroke, b: Stroke) -> bool {
    a.code() == b.code()
}

const fn says_same(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut n = 0;
    while n < a.len() {
        if a[n] != b[n] {
            return false;
        }
        n += 1;
    }
    true
}

/// What a page keeps of its keys: whether single letters are heard, and what the last key left on the screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Keyboard {
    letters: Switch,
    now: Now,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Now {
    /// The actions whose keys were pressed, each a list in the one before it; none at rest.
    After(Vec<Verb>),
    /// The action done last, by its place. While its key is held it goes on with this action, and with no other.
    Did(Vec<Verb>),
    /// What was asked for last and why it could not be done, in words. `nth` tells one refusal from the next.
    Refused {
        words: String,
        nth: u32,
    },
    Help,
}

impl Now {
    const REST: Now = Now::After(Vec::new());
}

/// What a page's message holds of its keys: [`Keyboard::heard`] reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pressed<M>(Did<M>);

#[derive(Debug, Clone, PartialEq, Eq)]
enum Did<M> {
    /// The message, boxed because it stands in the page's own, and the place of its action.
    Act(Box<M>, Vec<Verb>),
    Keyboard(Keyboard),
}

impl Default for Keyboard {
    fn default() -> Self {
        Self::new(Switch::On)
    }
}

impl Keyboard {
    /// The layer that the sheet of keys stands in, for the application's list of its layers ([`Named`](crate::stack::Named)).
    pub const LAYER: LayerId = LayerId("keys");

    /// A keyboard at rest. `letters` is what the person chose the last time ([`Keyboard::letters`]).
    #[must_use]
    pub const fn new(letters: Switch) -> Self {
        let now = Now::REST;
        Self { letters, now }
    }

    /// Whether keys that are one letter, digit or sign are heard. The person switches it in the sheet of keys, and an
    /// application that keeps it keeps it for all its pages.
    #[must_use]
    pub const fn letters(&self) -> Switch {
        self.letters
    }

    /// The message of an action, if one was pressed. The page's `update` goes on with it.
    pub fn heard<M>(&mut self, pressed: Pressed<M>) -> Option<M> {
        match pressed.0 {
            Did::Act(m, path) => {
                self.now = Now::Did(path);
                Some(*m)
            }
            Did::Keyboard(keyboard) => {
                *self = keyboard;
                None
            }
        }
    }

    /// `offers` with this keyboard, to draw and to hear. `say` is the page's own message for [`Pressed`]. There is no
    /// help key and no sheet: [`Keyboard::with_sheet`] brings both.
    #[must_use]
    pub fn over<M: Clone + 'static>(&self, offers: Offers<M>, say: fn(Pressed<M>) -> M) -> Keys<M> {
        // Another page of the application can have left its sheet open.
        let keyboard = match self.now {
            Now::Help => self.with(Now::REST),
            Now::After(_) | Now::Did(_) | Now::Refused { .. } => self.clone(),
        };
        keyboard.keys(offers, say, Offers::default())
    }

    /// The page of `draw`, with its sheet. The page hears the keys, `?` and F1 among them, which open the sheet. In it the
    /// person turns single letters off.
    #[must_use]
    pub fn with_sheet<M: Clone + 'static>(
        &self,
        offers: Offers<M>,
        say: fn(Pressed<M>) -> M,
        draw: impl FnOnce(&Keys<M>) -> El<M>,
    ) -> Node<M> {
        let keys = self.helped(offers, say);
        keys.hears(draw(&keys)).child(keys.sheet()).node()
    }

    fn helped<M: Clone + 'static>(&self, offers: Offers<M>, say: fn(Pressed<M>) -> M) -> Keys<M> {
        let turned = self.with(match self.now {
            Now::Help => Now::REST,
            Now::After(_) | Now::Did(_) | Now::Refused { .. } => Now::Help,
        });
        let help = crate::offers![Verb::HELP => Can::now(say(Pressed(Did::Keyboard(turned))))];
        self.keys(offers, say, help)
    }

    fn keys<M: Clone + 'static>(
        &self,
        offers: Offers<M>,
        say: fn(Pressed<M>) -> M,
        help: Offers<M>,
    ) -> Keys<M> {
        let act = move |path: &[Verb], m| say(Pressed(Did::Act(Box::new(m), path.to_vec())));
        let offers = offers.told(&[], act).then(help);
        Keys {
            keyboard: self.clone(),
            offers: offers.heeding(self.letters),
            say,
        }
    }

    fn with(&self, now: Now) -> Self {
        let letters = self.letters;
        Self { letters, now }
    }
}

/// A page's [`Offers`] and its [`Keyboard`], of which everything about keys is drawn and heard.
///
/// ```
/// use components::{Can, Keyboard, Pressed, Verb, offers};
/// use viewtree::{Node, Tag, node::el};
///
/// #[derive(Clone)]
/// enum Msg { Next, Keys(Pressed<Msg>) }
///
/// fn update(row: &mut usize, keyboard: &mut Keyboard, msg: Msg) {
///     match msg {
///         Msg::Next => *row += 1,
///         Msg::Keys(pressed) => if let Some(msg) = keyboard.heard(pressed) { update(row, keyboard, msg) },
///     }
/// }
///
/// fn view(row: usize, keyboard: &Keyboard) -> Node<Msg> {
///     let next = if row < 9 { Can::now(Msg::Next) } else { Can::not("This is the last one") };
///     keyboard.with_sheet(offers![Verb::NEXT => next], Msg::Keys, |keys| {
///         el(Tag::Div).child(keys.button(Verb::NEXT)).child(keys.line())
///     })
/// }
/// ```
#[derive(Debug, Clone)]
pub struct Keys<M> {
    keyboard: Keyboard,
    offers: Offers<M>,
    say: fn(Pressed<M>) -> M,
}

/// A list and the actions that lead to it.
struct Here<'a, M> {
    path: &'a [Verb],
    offers: &'a Offers<M>,
}

impl<M: Clone + 'static> Keys<M> {
    /// The actions of the page itself, the nearest first: a list that a second key chooses from counts once.
    pub(crate) fn verbs(&self) -> impl Iterator<Item = Verb> {
        self.offers.0.iter().map(|offer| offer.verb)
    }

    /// The action as a button that a screen reader calls `name`, showing `face` and then its first key. `None` where the
    /// page does not have the action.
    pub(crate) fn faced(
        &self,
        verb: Verb,
        name: String,
        mut face: Vec<Node<Never>>,
    ) -> Option<Node<M>> {
        let offer = self.offers.at(verb)?;
        let key = offer.keys.first();
        face.extend(key.map(|key| view! { Span "key" [key.keycap()] }));
        Some(self.drawn(&[], offer, Shows::drawn(name, face), When::Release))
    }

    /// [`Keys::faced`] with the action's own words.
    pub(crate) fn keyed(&self, verb: Verb) -> Option<Node<M>> {
        let words = view! { Span [verb.says] };
        self.faced(verb, verb.says.into(), vec![words])
    }

    /// Every action, the nearest first. Each has the keys that are heard for it now, as a palette or a menu shows it.
    #[must_use]
    pub fn rows(&self) -> Vec<Row<'_, M>> {
        self.offers.rows()
    }

    /// `page` hears the keys. It is the outermost element of a page that has no sheet of keys.
    #[must_use]
    pub fn hears(&self, page: El<M>) -> El<M> {
        let keys = self.clone();
        page.strokes(move |struck| keys.struck(struck))
    }

    /// The action as a button, or why it cannot be done now; nothing where the page does not have the action.
    #[must_use]
    pub fn button(&self, verb: Verb) -> Option<Node<M>> {
        self.button_as(verb, verb.says, When::Release)
    }

    /// The button with what it shows, and when a finger's press acts. The keys act as they go down.
    ///
    /// ```
    /// # use components::{Keys, Shows, Verb};
    /// # use viewtree::{Node, Stroke::{Char, Enter}, When, view};
    /// const LOOP: Verb = Verb::new("Loop", &[Char(' '), Enter]);
    /// fn disc<M: Clone + 'static>(keys: &Keys<M>, sounds: bool) -> Option<Node<M>> {
    ///     let (words, when) = if sounds { ("Close the loop", When::Down) } else { ("Record", When::Release) };
    ///     keys.button_as(LOOP, Shows::drawn(words, vec![view! { Span "disc" [] }]), when)
    /// }
    /// ```
    #[must_use]
    pub fn button_as(&self, verb: Verb, shows: impl Into<Shows>, when: When) -> Option<Node<M>> {
        let offer = self.offers.at(verb)?;
        Some(self.drawn(&[], offer, shows, when))
    }

    /// `el` does the action when it is pressed. It says why when the action cannot be done now. For an area that is no button,
    /// such as half of a slide.
    #[must_use]
    pub fn presses(&self, el: El<M>, verb: Verb) -> El<M> {
        match self.offers.at(verb) {
            Some(offer) => el.on(Listener::Press(
                When::Release,
                self.does(&[], verb, &offer.can),
            )),
            None => el,
        }
    }

    /// What the last press left to say. It is the keys that can follow it, or why its action could not be done. A reason
    /// goes after a few seconds, or at the next press. It takes no room while there is nothing to say.
    #[must_use]
    pub fn said(&self) -> Node<M> {
        let told = match &self.keyboard.now {
            Now::Help | Now::Did(_) => None,
            Now::After(_) => match self.here() {
                Here { path: [], .. } => None,
                Here { path, offers } => {
                    let words = path.iter().map(|verb| verb.says).collect::<Vec<_>>();
                    let next = offers.0.iter().map(|offer| {
                        let shows = Shows::drawn(offer.verb.says, vec![named(offer)]);
                        self.drawn(path, offer, shows, When::Release)
                    });
                    Some((
                        "after".to_owned(),
                        view! { Div "keys-after" [
                            view! { Span "keys-first" [words.join(" ")] },
                            next.collect::<Vec<_>>(),
                        ] },
                    ))
                }
            },
            Now::Refused { words, nth } => Some((
                format!("refused {nth}"),
                view! { P "keys-why" [words.as_str()] },
            )),
        };
        el(Tag::Div)
            .set(Class, "keys-said")
            .set(Attr::Role, "status")
            .named(told)
            .node()
    }

    /// One line at the foot of a page. It holds [`Keys::said`], a few of the actions with their keys, and the button that opens
    /// the sheet, if the page has one. A narrow screen has no keyboard and has only what [`Keys::said`] says.
    #[must_use]
    pub fn line(&self) -> Node<M> {
        let told = |offer: &&Offer<M>| !offer.keys.is_empty() && offer.verb != Verb::HELP;
        let few = self.offers.0.iter().filter(told).map(|offer| {
            let refused = matches!(offer.can, Can::Not(_)).then_some("true");
            el(Tag::Span)
                .set(Class, "keys-one")
                .set(AriaDisabled, refused)
                .child(named(offer))
                .node()
        });
        let after = !self.here().path.is_empty();
        view! { Div "keys-line" [
            self.said(),
            (!after).then(|| view! { Div "keys-few" [few.collect::<Vec<_>>()] }),
            self.offers.at(Verb::HELP).map(|help| {
                let shows = Shows::drawn(Verb::HELP.says, vec![named(help)]);
                self.drawn(&[], help, shows, When::Release)
            }),
        ] }
    }

    /// The sheet of every action with its keys, while it is open. A press on one does it.
    fn sheet(&self) -> Option<Node<M>> {
        let fold = match self.keyboard.now {
            Now::Help => Fold::Open,
            Now::After(_) | Now::Did(_) | Now::Refused { .. } => Fold::Shut,
        };
        let sheet = Sheet::new(
            Keyboard::LAYER,
            "What you can do here",
            fold,
            "keys-body",
            Edge::Foot(Inset::NONE),
            Opener::Page,
        );
        sheet.drawn(self.turned(Now::REST), || {
            let all = self.rows().into_iter().enumerate().map(|(n, row)| {
                let ways = row.keys.iter().map(|way| {
                    let keys = way.iter().enumerate().map(|(n, &key)| {
                        view! { Span [(n > 0).then_some(" "), key.keycap()] }
                    });
                    view! { Span "key" [keys.collect::<Vec<_>>()] }
                });
                let refused = row.can.err();
                let does = |f: &Handler<_, _>| Go::Press(When::Release, f.clone());
                let kids = vec![
                    view! { Span "keys-words" [
                        row.words,
                        refused.map(|why| view! { Span "why" [why] }),
                    ] },
                    view! { Span "keys-ways" [ways.collect::<Vec<_>>()] },
                ];
                let drawn = Go::tap(row.can.ok().map(does), "tap keys-row", kids, |e, _| {
                    e.set(AriaDisabled, refused.map(|_| "true"))
                });
                (n.to_string(), drawn)
            });
            let letters = self.keyboard.letters;
            let other = Keyboard {
                letters: letters.flip(),
                now: Now::Help,
            };
            let turn = Go::Act((self.say)(Pressed(Did::Keyboard(other))));
            let hint = "Better off if you speak to your computer, or press letters by accident. F1 opens this list either way.";
            self.hears(el(Tag::Div))
                .child(column([
                    ("all", rows(all).into()),
                    (
                        "letters",
                        toggle(Role::Switch, "Single letters are keys", letters, turn),
                    ),
                    ("hint", sentence(Telling::Note, hint)),
                ]))
                .node()
        })
    }

    /// The list that the next key chooses from. A path whose actions are no longer offered leads nowhere, so it is the
    /// page's own.
    fn here(&self) -> Here<'_, M> {
        let Now::After(path) = &self.keyboard.now else {
            return Here {
                path: &[],
                offers: &self.offers,
            };
        };
        self.under(path).map_or(
            Here {
                path: &[],
                offers: &self.offers,
            },
            |offers| Here { path, offers },
        )
    }

    fn under(&self, path: &[Verb]) -> Option<&Offers<M>> {
        path.iter()
            .try_fold(&self.offers, |offers, &verb| match &offers.at(verb)?.can {
                Can::Then(offers) => Some(offers),
                Can::Now(_) | Can::Not(_) => None,
            })
    }

    /// The message of a stroke; none leaves the key to the browser.
    fn struck(&self, Struck { stroke, beat, at }: Struck) -> Option<M> {
        match beat {
            Beat::Again => {
                let Now::Did(path) = &self.keyboard.now else {
                    return None;
                };
                let (&verb, before) = path.split_last()?;
                let (heard, can) = self.under(before)?.answer(stroke)?;
                (heard == verb && verb.held == Held::GoesOn)
                    .then(|| self.does(before, verb, can).call(at))
            }
            Beat::First if self.keyboard.now == Now::Help => {
                let help = |(verb, _)| verb == Verb::HELP;
                (stroke == Stroke::Escape || self.offers.answer(stroke).is_some_and(help))
                    .then(|| self.turned(Now::REST))
            }
            Beat::First => {
                let Here { path, offers } = self.here();
                match (offers.answer(stroke), path, stroke) {
                    (Some((verb, can)), _, _) => Some(self.does(path, verb, can).call(at)),
                    (None, [], _) => None,
                    // A chord is no second key: it is the page's own, or the browser's.
                    (None, _, Stroke::Ctrl(_)) => {
                        let (verb, can) = self.offers.answer(stroke)?;
                        Some(self.does(&[], verb, can).call(at))
                    }
                    (None, _, _) => Some(self.turned(Now::REST)),
                }
            }
        }
    }

    /// What a press of `verb`, in the list that `path` leads to, makes, by its key and by its button alike.
    fn does(&self, path: &[Verb], verb: Verb, can: &Can<M>) -> Handler<Moment, M> {
        match can {
            Can::Now(does) => does.clone(),
            Can::Then(_) => always(self.turned(Now::After([path, &[verb]].concat()))),
            Can::Not(why) => {
                let words = format!("{}: {why}", verb.says);
                let nth = match self.keyboard.now {
                    Now::Refused { nth, .. } => nth.wrapping_add(1),
                    Now::After(_) | Now::Did(_) | Now::Help => 0,
                };
                always(self.turned(Now::Refused { words, nth }))
            }
        }
    }

    fn turned(&self, now: Now) -> M {
        (self.say)(Pressed(Did::Keyboard(self.keyboard.with(now))))
    }

    fn drawn(
        &self,
        path: &[Verb],
        offer: &Offer<M>,
        shows: impl Into<Shows>,
        when: When,
    ) -> Node<M> {
        match &offer.can {
            Can::Not(why) => crate::button_unavailable(shows, why.as_str()),
            Can::Now(_) | Can::Then(_) => {
                let go = Go::Press(when, self.does(path, offer.verb, &offer.can));
                Tone::Quiet.tap(&shows.into(), go, |e| e.shortcuts(&offer.keys))
            }
        }
    }
}

/// The first key of an action, and its words.
fn named<A, M: 'static>(offer: &Offer<A>) -> Node<M> {
    let key = offer
        .keys
        .first()
        .map(|&key| view! { Span "key" [key.keycap()] });
    view! { Span "keys-named" [key, view! { Span [offer.verb.says] }] }
}

/// The line and the sheet in each state, over the actions of a list of recipes.
#[must_use]
pub(crate) fn catalogue() -> Vec<Catalogued> {
    const GO_TO: Verb = Verb::new("Go to", &[Stroke::Char('g')]);
    const SHOPPING: Verb = Verb::new("Shopping", &[Stroke::Char('s')]);
    const WEEK: Verb = Verb::new("This week", &[Stroke::Char('w')]);
    let keys = |letters, now| {
        let offers = crate::offers![
            Verb::NEXT => Can::now(()),
            Verb::OPEN => Can::now(()),
            Verb::UNDO => Can::not("Nothing to undo"),
            GO_TO => crate::offers![
                SHOPPING => Can::now(()),
                WEEK => Can::not("No week is planned"),
            ],
        ];
        Keyboard { letters, now }.helped(offers, |_| ())
    };
    let rest = || keys(Switch::On, Now::REST);
    let undo = || {
        keys(
            Switch::On,
            Now::Refused {
                words: "Undo: Nothing to undo".to_owned(),
                nth: 0,
            },
        )
    };
    let mut all = crate::catalogue::states(
        "keys_line",
        [
            ("at rest", rest().line()),
            (
                "after a first key",
                keys(Switch::On, Now::After(vec![GO_TO])).line(),
            ),
            ("an action refused", undo().line()),
            ("single letters off", keys(Switch::Off, Now::REST).line()),
        ],
    );
    all.extend(crate::catalogue::states(
        "keys_sheet",
        [
            ("open", slot(keys(Switch::On, Now::Help).sheet())),
            (
                "open, single letters off",
                slot(keys(Switch::Off, Now::Help).sheet()),
            ),
        ],
    ));
    all
}
