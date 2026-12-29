//! A talk: messages in order, and everything else in its drawing derived from them.
//!
//! What stands over a message is read from the message before it and from no other. What stands under one is how far it
//! has got, said once, at the last message it is true of. So a message that comes changes at most two others: the one after
//! it, and the one that no longer says how far it has got, because the new one says it.
//!
//! None of this reads what is said, so that is the parameter of [`Message`]: words, or whatever a program says how to
//! draw ([`Content`]).

use std::collections::{BTreeMap, BTreeSet};
use std::hash::Hash;
use std::num::NonZeroU8;

use partnames::Attr::{Class, Role, Unfinished};
use partnames::gap::{Mark, STILL_TRYING, TRY_AGAIN};
use partnames::node::Never;
use partnames::optic::{Optic, Rows, over};
use partnames::{Moment, Node, view};

use crate::button::button;
use crate::catalogue::Catalogued;
use crate::disclosure::{Disclosure, Fold};
use crate::field::{Field, Unkeyed};
use crate::go::Go;
use crate::instant::instant;
use crate::label::label;
use crate::layout::{column, numbered};
use crate::lists::{Answered, Empty, Pile, pile};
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
/// [`Program::unanswered`](partnames::Program::unanswered) until it says them.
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

/// One message, which holds words or other [`Content`].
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

/// A message with what stands over it, and the words under it that no later message says again.
#[derive(Clone, PartialEq, Eq, Hash)]
struct Told<S> {
    message: Message<S>,
    over: Over,
    reached: Option<String>,
}

/// The foci of `O`, each as what is told of it, under `O`'s own marks.
struct Spoken<'a, O>(&'a O);

impl<A, S: 'static, O: Optic<A>> Optic<(&A, BTreeMap<O::Key, Told<S>>)> for Spoken<'_, O> {
    type Key = O::Key;
    type Focus = Told<S>;
    fn keys(&self, (a, _): &(&A, BTreeMap<O::Key, Told<S>>)) -> Vec<O::Key> {
        self.0.keys(a)
    }
    fn at<'a>(
        &self,
        (_, spoken): &'a (&A, BTreeMap<O::Key, Told<S>>),
        key: &O::Key,
    ) -> Option<&'a Self::Focus> {
        spoken.get(key)
    }
    fn mark<'a>(
        &self,
        (a, _): &'a (&A, BTreeMap<O::Key, Told<S>>),
        key: &O::Key,
        now: u64,
    ) -> Mark<'a> {
        self.0.mark(a, key, now)
    }
}

/// The foci of `optic` in `a` as messages, in the optic's order: a bubble each, those of one person together, and a time
/// over the first and wherever an hour or more lies between two neighbours. A name stands over a run when more than one other person writes; a
/// screen reader always hears it. How far a message has got, "Not saved yet" or its [`Reached`], stands once, under the
/// last it is true of. A refused message says why under its bubble and has "Try again", which gives `lift` the message's
/// own key and [`Tap::Again`], so what is sent again is that message. A page with one talk opens it at its end and keeps
/// that in sight.
///
/// A message may hold any [`Content`]. An act of it comes to `lift` as [`Tap::Said`], and what stands over and
/// under a message does not depend on what it holds.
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
    S: Content,
    M: Clone + 'static,
{
    let keys = optic.keys(a);
    let messages: Vec<(O::Key, Message<S>)> = keys
        .into_iter()
        .filter_map(|key| {
            let message = message(&key, optic.at(a, &key)?, with);
            Some((key, message))
        })
        .collect();
    let others: BTreeSet<&By> = messages
        .iter()
        .map(|(_, message)| &message.by)
        .filter(|by| matches!(by, By::Other(_)))
        .collect();
    let names = if others.len() > 1 {
        Names::Seen
    } else {
        Names::Unseen
    };
    let mut later = BTreeSet::new();
    let mut under: Vec<Option<String>> = messages
        .iter()
        .rev()
        .map(|(key, message)| {
            reached(message, &optic.mark(a, key, now))
                .filter(|words| later.insert(*words))
                .map(str::to_owned)
        })
        .collect();
    under.reverse();
    let before = std::iter::once(None).chain(messages.iter().map(|(_, message)| Some(message)));
    let told = messages
        .iter()
        .zip(before)
        .zip(under)
        .map(|(((key, message), before), reached)| {
            let told = Told {
                message: message.clone(),
                over: Over::after(before, message, names),
                reached,
            };
            (key.clone(), told)
        })
        .collect();
    let rows = over(
        &Spoken(optic),
        &(a, told),
        now,
        &(),
        row::<O::Key, S>,
        name,
        lift,
    );
    match Pile::of(answered, rows, Rows::is_empty).rows(empty.into()) {
        // A screen reader says what comes to a log.
        Ok(rows) => view! { Div "talk" {Role => "log"} [pile("said", "", rows)] },
        Err(status) => view! { Div "talk" [status] },
    }
}

#[allow(clippy::trivially_copy_pass_by_ref)] // `Draw` lends what a row reads
fn row<K, S: Content>(
    _: &K,
    Told {
        message,
        over,
        reached,
    }: &Told<S>,
    mark: Mark<'_>,
    (): &(),
) -> Node<Tap<S::Act>> {
    let who = |names| match (&message.by, names) {
        (By::Me(_), _) => heard_only("You"),
        (By::Other(name), Names::Unseen) => heard_only(name.as_str()),
        (By::Other(name), Names::Seen) => view! { P "by" [name.as_str()] },
    };
    let (goes, over) = match *over {
        Over::Time(names) => (
            "first",
            vec![view! { P "when" [instant(message.at)] }, who(names)],
        ),
        Over::Name(names) => ("first", vec![who(names)]),
        Over::Nothing => ("next", Vec::new()),
    };
    let side = match message.by {
        By::Me(_) => "mine",
        By::Other(_) => "theirs",
    };
    let under = match mark {
        Mark::Quiet | Mark::StillTrying => reached
            .iter()
            .map(|words| view! { P "reached" [words.as_str()] })
            .collect(),
        Mark::Refused { words } => vec![refused(words), button(TRY_AGAIN, Go::Act(Tap::Again))],
    };
    // What is said stays the element it is, whatever comes over and under it.
    view! {
        Div "" {Class => format!("message {side} {goes}")} [
            view! { Div "over" [over] },
            bubble(message.said.drawn()),
            view! { Div "under" [under] },
        ]
    }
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

/// A talk in each of its states, and the pages that hold one.
#[must_use]
pub(crate) fn catalogue() -> Vec<Catalogued> {
    fn drawn<S: Content>(answered: Answered, told: &Vec<(Message<S>, Fate)>) -> Node<()> {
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
