//! A talk: messages in order, and everything else in its drawing derived from them.
//!
//! What stands over a message is read from the message before it and from no other. What stands under one is how far it
//! has got, said once, at the last message it is true of. So a message that comes changes at most two others: the one after
//! it, and the one that no longer says how far it has got, because the new one says it.
//!
//! None of this reads what is said, so that is the parameter of [`Message`]: words, whatever a program says how to
//! draw ([`Content`]), or a bubble that it has drawn ([`Filling`]).

use std::collections::BTreeSet;
use std::hash::Hash;
use std::num::NonZeroU8;
use std::rc::Rc;

use partnames::Attr::{Class, Role, Unfinished};
use partnames::gap::{Mark, STILL_TRYING, TRY_AGAIN};
use partnames::node::{Never, lazy};
use partnames::optic::Optic;
use partnames::{Moment, Node, Tag, view};

use crate::button::button;
use crate::catalogue::Catalogued;
use crate::disclosure::{Disclosure, Fold};
use crate::field::{Field, Unkeyed};
use crate::go::Go;
use crate::instant::instant;
use crate::label::label;
use crate::layout::{self, column, numbered};
use crate::lists::{Answered, Empty, Pile};
use crate::senses::heard_only;
use crate::shell::{Back, Body, Write, page};
use crate::title::refused;

/// Who said a message.
/// Another person is the name the reader knows them by, so two people need two names.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum By {
    Me(Reached),
    Other(String),
}

/// How far a message is.
/// It is saved, or it is as far as these words say ("With them").
/// The words are an answer to the reader's write, so they do not wait behind "1 update". A
/// [`Page`](viewtree::page::Page) sees to it; a program without one keeps the message in
/// [`Sealed::unanswered`](partnames::Sealed::unanswered) until it says them.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Reached {
    Saved,
    Further(String),
}

impl By {
    /// Whether the same person speaks, however far their messages have got.
    fn goes_on(&self, before: &Self) -> bool {
        match (before, self) {
            (Self::Me(_), Self::Me(_)) => true,
            (Self::Other(before), Self::Other(name)) => before == name,
            (Self::Me(_), Self::Other(_)) | (Self::Other(_), Self::Me(_)) => false,
        }
    }
}

/// One message: words, [`Content`] or a [`Bubble`].
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Message<S = String> {
    pub by: By,
    pub at: Moment,
    pub said: S,
}

/// What a message can hold: data, and how it is drawn.
/// A message is not drawn again while its data and the frame around it stay the same, so keep a typeset answer as the key
/// of its [`block`](partnames::node::block). An id in the drawing, such as the one of a [`Disclosure`](crate::Disclosure),
/// is the only one on its page when it is made from the data.
pub trait Content: Clone + Hash + 'static {
    /// What a person can do in it.
    type Act: Clone + 'static;
    fn drawn(&self) -> Bubble<Self::Act>;
}

impl Content for String {
    type Act = Never;
    fn drawn(&self) -> Bubble<Never> {
        Bubble::Words(self.clone())
    }
}

/// What a [`talk`] takes: a [`Content`] or a drawn [`Bubble`].
///
/// The difference is when a message is drawn again. A content is data, so its message is drawn again only when the data
/// or the frame around it changed. A bubble that the program has drawn itself, such as a card with the controls that its
/// state gives it, has nothing to compare, so every message is drawn at each step: keep a long talk a [`Content`].
pub trait Filling: Clone + 'static {
    /// What a person can do in it.
    type Act: Clone + 'static;
    /// The list of `messages`, each under its name, in the frame that `draw` puts around it.
    #[doc(hidden)]
    fn listed<F: Hash + 'static, M: 'static>(
        messages: Vec<(String, F, Self)>,
        draw: fn(&F, Bubble<Self::Act>) -> Node<M>,
    ) -> Node<M>;
}

/// A message of a list under its name, shared by the list and by its own row.
type Seat<F, S> = (String, Rc<(F, S)>);

impl<S: Content> Filling for S {
    type Act = S::Act;
    fn listed<F: Hash + 'static, M: 'static>(
        messages: Vec<(String, F, Self)>,
        draw: fn(&F, Bubble<S::Act>) -> Node<M>,
    ) -> Node<M> {
        let rows: Vec<Seat<F, S>> = messages
            .into_iter()
            .map(|(name, frame, said)| (name, Rc::new((frame, said))))
            .collect();
        lazy(
            |(rows, draw)| {
                said(rows.iter().map(|(name, row)| {
                    let row = (Rc::clone(row), *draw);
                    let drawn = lazy(|(row, draw)| draw(&row.0, row.1.drawn()), row);
                    (name.clone(), drawn)
                }))
            },
            (rows, draw),
        )
    }
}

impl<A: Clone + 'static> Filling for Bubble<A> {
    type Act = A;
    fn listed<F: Hash + 'static, M: 'static>(
        messages: Vec<(String, F, Self)>,
        draw: fn(&F, Bubble<A>) -> Node<M>,
    ) -> Node<M> {
        said(
            messages
                .into_iter()
                .map(|(name, frame, bubble)| (name, draw(&frame, bubble))),
        )
    }
}

fn said<M>(rows: impl IntoIterator<Item = (String, Node<M>)>) -> Node<M> {
    layout::pile(Tag::Ul, "said", "", rows)
}

/// What stands in the bubble of a message.
/// The acts that a message offers are part of it, and stand at its foot as [`button`]s in a [`row`](crate::row).
#[derive(Debug, Clone)]
pub enum Bubble<A> {
    /// Words, with their own line breaks.
    Words(String),
    /// Any parts. One that is wider than the bubble scrolls in it.
    Drawn(Node<A>),
    /// The parts so far of a message that is still being written: a ring under them says that more comes, and
    /// `aria-busy` asks a screen reader to wait for the whole.
    Growing(Node<A>),
}

/// What a person does at a message: sends a refused one again, or an act of what it holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tap<A> {
    Again,
    Said(A),
}

/// Two neighbours this far apart, whichever clock is ahead, have the later one's time between them.
const PAUSE: u64 = 60 * 60 * 1000;

/// Whether another person's name is for the eye too, which it is when more than one of them writes.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Names {
    Seen,
    Unseen,
}

/// What stands over a message.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Over {
    /// Its time, and who says it.
    Time(Names),
    /// Who says it.
    Name(Names),
    /// Nothing: the same person goes on.
    Nothing,
}

impl Over {
    fn after<S>(before: Option<&Message<S>>, message: &Message<S>, names: Names) -> Self {
        match before {
            Some(before) if before.at.0.abs_diff(message.at.0) < PAUSE => {
                if message.by.goes_on(&before.by) {
                    Self::Nothing
                } else {
                    Self::Name(names)
                }
            }
            Some(_) | None => Self::Time(names),
        }
    }
}

/// How far a message has got, in words. A refused one says why itself, each its own.
fn reached<'a, S>(message: &'a Message<S>, mark: &Mark<'_>) -> Option<&'a str> {
    match (mark, &message.by) {
        (Mark::StillTrying, _) => Some(STILL_TRYING),
        (Mark::Quiet, By::Me(Reached::Further(words))) => Some(words),
        (Mark::Quiet, By::Me(Reached::Saved) | By::Other(_)) | (Mark::Refused { .. }, _) => None,
    }
}

/// The foci of `optic` in `a` as messages, in the optic's order: a bubble each, those of one person together, and a time
/// over the first and wherever an hour or more lies between two neighbours. A name stands over a run when more than one other person writes; a
/// screen reader always hears it. How far a message has got, "Not saved yet" or its [`Reached`], stands once, under the
/// last it is true of. A refused message says why under its bubble and has "Try again", which gives `lift` the message's
/// own key and [`Tap::Again`], so what is sent again is that message. A page with one talk opens it at its end and keeps
/// that in sight.
///
/// A message may hold any [`Content`], or a [`Bubble`] that the program has drawn ([`Filling`]). An act of it comes to
/// `lift` as [`Tap::Said`], and what stands over and under a message does not depend on what it holds.
///
/// ```
/// use components::{Answered, By, Message, Reached, Tap, talk};
/// use std::collections::BTreeMap;
/// use viewtree::{Moment, optic::All};
/// let said = BTreeMap::from([(1, "Hi")]);
/// let shown = talk(
///     &All::new(), &said, Answered::In, 0, "Nothing.", &(),
///     |n, words, ()| Message { by: By::Me(Reached::Saved), at: Moment(*n), said: (*words).to_owned() },
///     |n| n.to_string(),
///     |n, Tap::Again| *n,
/// );
/// ```
///
/// # The answer to a message
///
/// Give an answer its row when the question is sent: a [`Bubble::Growing`] under the key that the answer will have.
/// The answer then rewrites that row, so it is no new row, and while the row is the last in view it shows as it comes.
///
/// A row that another message follows waits, as any rewrite above the end does. So keep the question in
/// [`Sealed::unanswered`](partnames::Sealed::unanswered) until the answer is whole: what the reading that takes it out
/// rewrites shows at once, wherever the row stands. Parts of an answer that come before that reading still wait there.
///
/// Say how an answer failed in the same row. A row that is taken away stays on the screen, unless the same reading puts
/// the question in [`Sealed::refused`](partnames::Sealed::refused), which shows everything at once. An answer under
/// another key is a new row, and is told as any other that a reading brings. A
/// [`Page`](partnames::page::Page) program seals what its store has not taken, so this holds there only until the
/// store takes the question; after that the last row still shows its answer.
///
/// ```
/// # use components::{Answered, Bubble, By, Message, Reached, label, talk};
/// # use std::collections::{BTreeMap, BTreeSet};
/// # use viewtree::program::Hearing;
/// # use viewtree::state::ObjectKey;
/// # use viewtree::still::News;
/// # use viewtree::{Covered, Moment, Node, Program, Runtime, Sealed, optic::All};
/// # #[derive(Clone, Default)]
/// # struct Model { answer: Option<&'static str>, ada: bool }
/// # struct Kitchen;
/// # impl Program for Kitchen {
/// #     type Model = Model;
/// #     type Msg = Model;
/// #     type Effect = ();
/// #     type Flags = ();
/// #     type Slot = ();
/// #     type Sub = ();
/// #     fn init((): ()) -> (Model, Vec<()>) { (Model::default(), Vec::new()) }
/// #     fn update(model: &mut Model, read: Model) -> Vec<()> { *model = read; Vec::new() }
/// fn view(model: &Model) -> Node<Model> {
///     let me = By::Me(match model.answer {
///         None => Reached::Further("With the kitchen".into()),
///         Some(_) => Reached::Saved,
///     });
///     let mut said = BTreeMap::from([(1, (me, Bubble::<()>::Words("Dinner?".into())))]);
///     if model.ada {
///         said.insert(2, (By::Other("Ada".into()), Bubble::Words("For me too.".into())));
///     }
///     // The answer's row is here from the start, under the key that it keeps.
///     let answer = match model.answer {
///         None => Bubble::Growing(label("Thinking")),
///         Some(words) => Bubble::Words(words.into()),
///     };
///     said.insert(3, (By::Other("Kitchen".into()), answer));
///     talk(
///         &All::new(), &said, Answered::In, 0, "Nothing.", &(),
///         |_, (by, said), ()| Message { by: by.clone(), at: Moment(0), said: said.clone() },
///         |n| n.to_string(),
///         |_, _| (),
///     )
/// #     .map({ let model = model.clone(); move |()| model.clone() })
/// }
/// fn sealed(model: &Model) -> Sealed {
///     let waits = model.answer.is_none().then(|| ObjectKey("dinner".into()));
///     Sealed { unanswered: waits.into_iter().collect(), refused: BTreeSet::new() }
/// }
/// # }
///
/// let (mut page, _) = Runtime::<Kitchen>::start(());
/// let in_view: Vec<u32> = page.rows().into_iter().map(|(id, _)| id).collect();
/// page.look(in_view.first().copied(), &in_view);
///
/// // One reading brings the answer, and a message of another person before it.
/// let read = Model { answer: Some("Porridge."), ada: true };
/// let (frame, _) = page.hear(read, Hearing::Reading, &Covered::default());
/// let shows = |words: &str| frame.patches.windows(words.len()).any(|at| at == words.as_bytes());
/// assert!(shows("Porridge.") && !shows("For me too."));
/// assert_eq!(page.news(), News::New { rows: 1 });
/// ```
#[allow(clippy::too_many_arguments)]
pub fn talk<A, O, W, S, M>(
    optic: &O,
    a: &A,
    answered: Answered,
    now: u64,
    empty: impl Into<Empty<M>>,
    with: &W,
    message: fn(&O::Key, &O::Focus, &W) -> Message<S>,
    name: fn(&O::Key) -> String,
    lift: fn(&O::Key, Tap<S::Act>) -> M,
) -> Node<M>
where
    O: Optic<A>,
    O::Key: Hash + 'static,
    S: Filling,
    M: Clone + 'static,
{
    let messages: Vec<(O::Key, Message<S>, Mark<'_>)> = optic
        .keys(a)
        .into_iter()
        .filter_map(|key| {
            let message = message(&key, optic.at(a, &key)?, with);
            let mark = optic.mark(a, &key, now);
            Some((key, message, mark))
        })
        .collect();
    let others: BTreeSet<&By> = messages
        .iter()
        .map(|(_, message, _)| &message.by)
        .filter(|by| matches!(by, By::Other(_)))
        .collect();
    let names = if others.len() > 1 {
        Names::Seen
    } else {
        Names::Unseen
    };
    let mut later = BTreeSet::new();
    let mut under: Vec<Under> = messages
        .iter()
        .rev()
        .map(|(_, message, mark)| match mark {
            Mark::Refused { words } => Under::Refused((*words).to_owned()),
            Mark::Quiet | Mark::StillTrying => Under::Reached(
                reached(message, mark)
                    .filter(|words| later.insert(*words))
                    .map(str::to_owned),
            ),
        })
        .collect();
    under.reverse();
    let before = std::iter::once(None).chain(messages.iter().map(|(_, message, _)| Some(message)));
    let over: Vec<Over> = messages
        .iter()
        .zip(before)
        .map(|((_, message, _), before)| Over::after(before, message, names))
        .collect();
    let rows: Vec<_> = messages
        .into_iter()
        .zip(over)
        .zip(under)
        .map(|(((key, message, _), over), under)| {
            let name = name(&key);
            let frame = Frame {
                key,
                by: message.by,
                at: message.at,
                over,
                under,
                lift,
            };
            (name, frame, message.said)
        })
        .collect();
    match Pile::of(answered, rows, Vec::is_empty).rows(empty.into()) {
        // A screen reader says what comes to a log.
        Ok(rows) => view! { Div "talk" {Role => "log"} [S::listed(rows, row)] },
        Err(status) => view! { Div "talk" [status] },
    }
}

/// What stands under a message.
#[derive(Hash)]
enum Under {
    /// The words of how far it has got, where no later message says them again.
    Reached(Option<String>),
    /// Why it was refused, over "Try again".
    Refused(String),
}

/// All of a message's row but what it holds: with that, everything its drawing depends on.
#[derive(Hash)]
struct Frame<K, L> {
    key: K,
    by: By,
    at: Moment,
    over: Over,
    under: Under,
    lift: L,
}

/// A frame whose lift takes what is tapped in the message with this key to the program's message.
type Framed<K, A, M> = Frame<K, fn(&K, Tap<A>) -> M>;

fn row<K: Clone + 'static, A: Clone + 'static, M: 'static>(
    frame: &Framed<K, A, M>,
    said: Bubble<A>,
) -> Node<M> {
    let who = |names| match (&frame.by, names) {
        (By::Me(_), _) => heard_only("You"),
        (By::Other(name), Names::Unseen) => heard_only(name.as_str()),
        (By::Other(name), Names::Seen) => view! { P "by" [name.as_str()] },
    };
    let (goes, over) = match frame.over {
        Over::Time(names) => (
            "first",
            vec![view! { P "when" [instant(frame.at)] }, who(names)],
        ),
        Over::Name(names) => ("first", vec![who(names)]),
        Over::Nothing => ("next", Vec::new()),
    };
    let side = match frame.by {
        By::Me(_) => "mine",
        By::Other(_) => "theirs",
    };
    let under = match &frame.under {
        Under::Reached(words) => words
            .iter()
            .map(|words| view! { P "reached" [words.as_str()] })
            .collect(),
        Under::Refused(words) => vec![refused(words), button(TRY_AGAIN, Go::Act(Tap::Again))],
    };
    // What is said stays the element it is, whatever comes over and under it.
    let drawn: Node<Tap<A>> = view! {
        Div "" {Class => format!("message {side} {goes}")} [
            view! { Div "over" [over] },
            bubble(said),
            view! { Div "under" [under] },
        ]
    };
    let (lift, key) = (frame.lift, frame.key.clone());
    drawn.map(move |tap| lift(&key, tap))
}

/// A message that is whole now is the element it was while it grew.
fn bubble<A: 'static>(said: Bubble<A>) -> Node<Tap<A>> {
    match said {
        Bubble::Words(words) => view! { P "bubble" [words] },
        Bubble::Drawn(parts) => view! { Div "bubble drawn" [parts.map(Tap::Said)] },
        Bubble::Growing(parts) => {
            view! { Div "bubble drawn" {Unfinished => "true"} [parts.map(Tap::Said)] }
        }
    }
}

/// What became of a message in the gallery.
#[derive(Clone, Copy)]
enum Fate {
    Kept,
    Late,
    Refused,
}

/// A message of the gallery with more than words.
#[derive(Clone, Hash)]
enum Part {
    /// A question, and what a person can answer.
    Card(&'static str, [&'static str; 2]),
    /// Steps that fold away, with the id of what is folded.
    Steps(Fold, &'static str),
    /// Lines wider than the bubble.
    Wide(&'static str),
    /// What is written so far.
    Growing(&'static str),
}

impl Content for Part {
    type Act = ();
    fn drawn(&self) -> Bubble<()> {
        match self {
            Self::Card(question, [yes, no]) => Bubble::Drawn(column([
                ("question", label(*question)),
                (
                    "acts",
                    crate::row([yes, no].map(|act| (*act, button(*act, Go::Act(()))))),
                ),
            ])),
            Self::Steps(fold, id) => Bubble::Drawn(column([
                (
                    "steps",
                    Disclosure::new("2 steps", *fold, *id).drawn("", (), || {
                        vec![numbered([
                            ("read", label("Read the recipe")),
                            ("halved", label("Halved the flour")),
                        ])]
                    }),
                ),
                ("answer", label("Take 60 g of flour.")),
            ])),
            Self::Wide(lines) => Bubble::Drawn(view! { Pre "" [*lines] }),
            Self::Growing(words) => Bubble::Growing(label(*words)),
        }
    }
}

/// Messages in their order, each with its fate.
struct Sent;

impl<S: 'static> Optic<Vec<(Message<S>, Fate)>> for Sent {
    type Key = usize;
    type Focus = Message<S>;
    fn keys(&self, a: &Vec<(Message<S>, Fate)>) -> Vec<usize> {
        (0..a.len()).collect()
    }
    fn at<'a>(&self, a: &'a Vec<(Message<S>, Fate)>, key: &usize) -> Option<&'a Message<S>> {
        a.get(*key).map(|(message, _)| message)
    }
    fn mark<'a>(&self, a: &'a Vec<(Message<S>, Fate)>, key: &usize, _now: u64) -> Mark<'a> {
        match a.get(*key) {
            None | Some((_, Fate::Kept)) => Mark::Quiet,
            Some((_, Fate::Late)) => Mark::StillTrying,
            Some((_, Fate::Refused)) => Mark::Refused {
                words: "Too many messages at once. Wait a minute.",
            },
        }
    }
}

/// A page of the gallery that holds `body` and the box with what is `typed`.
fn written(body: Node<()>, typed: &str) -> Node<()> {
    let words = Field::new(
        "write",
        "Write to Grace",
        Unkeyed::Lines {
            most: NonZeroU8::MIN.saturating_add(5),
        },
        typed,
    );
    let send = match typed {
        "" => Err("Write a message first".to_owned()),
        _ => Ok(Go::Act(())),
    };
    page(
        "Grace",
        Back::To("Talks".into(), Go::Link("#/".into())),
        Body::Writing(body, Write::new(&words, |_| (), "Send", send)),
    )
}

// Of a past year, as the picture of `instant` is.
const EVENING: i64 = 1_737_399_840_000;

fn told<S>(by: &By, minute: i64, said: S, fate: Fate) -> (Message<S>, Fate) {
    let at = Moment(EVENING + minute * 60_000);
    let by = by.clone();
    (Message { by, at, said }, fate)
}

/// A talk of messages that hold more than words.
fn more() -> Vec<(Message<Part>, Fate)> {
    let (me, grace) = (By::Me(Reached::Saved), By::Other("Grace".into()));
    let card = Part::Card("Change the recipe for everyone?", ["Change it", "Leave it"]);
    let wide =
        Part::Wide("flour   60 g   half of what the book says\nmilk   125 ml   warm, not hot");
    let kept = |by, minute, part| told(by, minute, part, Fate::Kept);
    vec![
        kept(&grace, 0, Part::Steps(Fold::Shut, "read")),
        kept(&me, 1, Part::Steps(Fold::Open, "weighed")),
        kept(&grace, 2, card),
        kept(&grace, 3, wide),
        kept(&grace, 4, Part::Growing("Next, melt the")),
    ]
}

/// A talk of bubbles that the program has drawn itself, as from a state that it holds.
fn already_drawn() -> Vec<(Message<Bubble<()>>, Fate)> {
    let (me, kitchen) = (By::Me(Reached::Saved), By::Other("Kitchen".into()));
    let change = column([
        ("question", label("Shall I change the recipe?")),
        (
            "acts",
            crate::row(["Change it", "Leave it"].map(|act| (act, button(act, Go::Act(()))))),
        ),
    ]);
    let kept = |by, minute, said| told(by, minute, said, Fate::Kept);
    vec![
        kept(&me, 0, Bubble::Words("Can I take oat milk?".into())),
        kept(&kitchen, 1, Bubble::Drawn(change)),
        kept(&kitchen, 2, Bubble::Growing(label("Thinking"))),
    ]
}

/// A talk in each of its states, and the pages that hold one.
#[must_use]
pub(crate) fn catalogue() -> Vec<Catalogued> {
    fn drawn<S: Filling>(answered: Answered, told: &Vec<(Message<S>, Fate)>) -> Node<()> {
        talk(
            &Sent,
            told,
            answered,
            0,
            "No messages yet.",
            &(),
            |_, message, ()| message.clone(),
            |n| format!("message-{n}"),
            |_, _| (),
        )
    }
    let said = |by: &By, minute, words: &str, fate| told(by, minute, words.to_owned(), fate);
    let me = || By::Me(Reached::Saved);
    let with_them = || By::Me(Reached::Further("With them".into()));
    let (grace, ada) = (By::Other("Grace".into()), By::Other("Ada".into()));
    let dinner = |last| {
        vec![
            said(&grace, 0, "Did you find the big pan?", Fate::Kept),
            said(&grace, 1, "It was behind the flour, I think.", Fate::Kept),
            said(&me(), 4, "Found it. Thank you!", Fate::Kept),
            said(
                &grace,
                1275,
                "I have two kilos of pears and no plan.",
                Fate::Kept,
            ),
            said(
                &me(),
                1277,
                "Porridge tomorrow, then a cake on Sunday if there are any left.",
                Fate::Kept,
            ),
            said(&me(), 1278, "I will bring the oats", last),
        ]
    };
    let late = vec![
        said(&grace, 0, "What do you need?", Fate::Kept),
        said(&me(), 1, "Milk", Fate::Late),
        said(&me(), 2, "And salt", Fate::Late),
    ];
    let arrived = vec![
        said(&grace, 0, "Are you home?", Fate::Kept),
        said(&with_them(), 1, "Yes, since six.", Fate::Kept),
        said(&with_them(), 2, "The soup is on.", Fate::Kept),
        said(&me(), 3, "Good night", Fate::Late),
    ];
    let three = vec![
        said(&grace, 0, "Who cooks on Friday?", Fate::Kept),
        said(&ada, 1, "Not me.", Fate::Kept),
        said(&ada, 2, "I did it last week.", Fate::Kept),
        said(&me(), 5, "Then I will.", Fate::Kept),
    ];
    let long = vec![
        said(
            &grace,
            0,
            "https://example.test/a-very-long-link-that-has-no-place-to-break-in-it-anywhere",
            Fate::Kept,
        ),
        said(&me(), 1, "First the butter.\nThen the sugar.", Fate::Kept),
    ];
    let none = Vec::<(Message, Fate)>::new;
    crate::catalogue::states(
        "talk",
        [
            ("loading", drawn(Answered::Waiting, &none())),
            ("two people", drawn(Answered::In, &dinner(Fate::Kept))),
            ("not saved yet", drawn(Answered::In, &late)),
            ("with them, and one not yet", drawn(Answered::In, &arrived)),
            ("refused", drawn(Answered::In, &dinner(Fate::Refused))),
            ("three people", drawn(Answered::In, &three)),
            ("a link and two lines", drawn(Answered::In, &long)),
            (
                "steps, a card, wide lines and one being written",
                drawn(Answered::In, &more()),
            ),
            ("drawn bubbles", drawn(Answered::In, &already_drawn())),
            (
                "a page without a message",
                written(drawn(Answered::In, &none()), ""),
            ),
            (
                "a short talk under an act, on a page",
                written(
                    column([
                        ("leave", button("Leave", Go::Act(()))),
                        ("talk", drawn(Answered::In, &late)),
                    ]),
                    "",
                ),
            ),
            (
                "a page to write on",
                written(drawn(Answered::In, &dinner(Fate::Kept)), "I will be hungry"),
            ),
        ],
    )
}
