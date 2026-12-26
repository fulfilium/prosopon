//! A talk: messages in order, and everything else in its drawing derived from them.
//!
//! What stands over a message is read from the message before it and from no other. What stands under one is how far it
//! has got, said once, at the last message it is true of. So a message that comes changes at most two others: the one after
//! it, and the one that no longer says how far it has got, because the new one says it.

use std::collections::{BTreeMap, BTreeSet};
use std::hash::Hash;
use std::num::NonZeroU8;

use partnames::Attr::{Class, Role};
use partnames::gap::{Mark, STILL_TRYING, TRY_AGAIN};
use partnames::optic::{Optic, Rows, over};
use partnames::{Moment, Node, view};

use crate::button::button;
use crate::catalogue::Catalogued;
use crate::field::{Field, Unkeyed};
use crate::go::Go;
use crate::instant::instant;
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

/// One message.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Message {
    pub by: By,
    pub at: Moment,
    pub words: String,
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
    fn after(before: Option<&Message>, message: &Message, names: Names) -> Self {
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
fn reached<'a>(said: &'a Message, mark: &Mark<'_>) -> Option<&'a str> {
    match (mark, &said.by) {
        (Mark::StillTrying, _) => Some(STILL_TRYING),
        (Mark::Quiet, By::Me(Reached::Further(words))) => Some(words),
        (Mark::Quiet, By::Me(Reached::Saved) | By::Other(_)) | (Mark::Refused { .. }, _) => None,
    }
}

/// A message with what stands over it, and the words under it that no later message says again.
#[derive(Clone, PartialEq, Eq, Hash)]
struct Told {
    said: Message,
    over: Over,
    reached: Option<String>,
}

/// The foci of `O`, each as what is told of it, under `O`'s own marks.
struct Spoken<'a, O>(&'a O);

impl<A, O: Optic<A>> Optic<(&A, BTreeMap<O::Key, Told>)> for Spoken<'_, O> {
    type Key = O::Key;
    type Focus = Told;
    fn keys(&self, (a, _): &(&A, BTreeMap<O::Key, Self::Focus>)) -> Vec<O::Key> {
        self.0.keys(a)
    }
    fn at<'a>(
        &self,
        (_, spoken): &'a (&A, BTreeMap<O::Key, Self::Focus>),
        key: &O::Key,
    ) -> Option<&'a Self::Focus> {
        spoken.get(key)
    }
    fn mark<'a>(
        &self,
        (a, _): &'a (&A, BTreeMap<O::Key, Self::Focus>),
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
/// own key, so what is sent again is that message. A page with one talk opens it at its end and keeps that in sight.
///
/// ```
/// use components::{Answered, By, Message, Reached, talk};
/// use std::collections::BTreeMap;
/// use viewtree::{Moment, optic::All};
/// let said = BTreeMap::from([(1, "Hi")]);
/// let shown = talk(
///     &All::new(), &said, Answered::In, 0, "Nothing.", &(),
///     |n, words, ()| Message { by: By::Me(Reached::Saved), at: Moment(*n), words: (*words).into() },
///     |n| n.to_string(),
///     |n, ()| *n,
/// );
/// ```
#[allow(clippy::too_many_arguments)]
pub fn talk<A, O, W, M>(
    optic: &O,
    a: &A,
    answered: Answered,
    now: u64,
    empty: impl Into<Empty<M>>,
    with: &W,
    message: fn(&O::Key, &O::Focus, &W) -> Message,
    name: fn(&O::Key) -> String,
    lift: fn(&O::Key, ()) -> M,
) -> Node<M>
where
    O: Optic<A>,
    O::Key: Hash + 'static,
    M: Clone + 'static,
{
    let keys = optic.keys(a);
    let said: Vec<(O::Key, Message)> = keys
        .into_iter()
        .filter_map(|key| {
            let said = message(&key, optic.at(a, &key)?, with);
            Some((key, said))
        })
        .collect();
    let others: BTreeSet<&By> = said
        .iter()
        .map(|(_, said)| &said.by)
        .filter(|by| matches!(by, By::Other(_)))
        .collect();
    let names = if others.len() > 1 {
        Names::Seen
    } else {
        Names::Unseen
    };
    let mut later = BTreeSet::new();
    let mut under: Vec<Option<String>> = said
        .iter()
        .rev()
        .map(|(key, said)| {
            reached(said, &optic.mark(a, key, now))
                .filter(|words| later.insert(*words))
                .map(str::to_owned)
        })
        .collect();
    under.reverse();
    let before = std::iter::once(None).chain(said.iter().map(|(_, said)| Some(said)));
    let told = said
        .iter()
        .zip(before)
        .zip(under)
        .map(|(((key, said), before), reached)| {
            let (said, over) = (said.clone(), Over::after(before, said, names));
            (
                key.clone(),
                Told {
                    said,
                    over,
                    reached,
                },
            )
        })
        .collect();
    let rows = over(
        &Spoken(optic),
        &(a, told),
        now,
        &(),
        bubble::<O::Key>,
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
fn bubble<K>(
    _: &K,
    Told {
        said,
        over,
        reached,
    }: &Told,
    mark: Mark<'_>,
    (): &(),
) -> Node<()> {
    let who = |names| match (&said.by, names) {
        (By::Me(_), _) => heard_only("You"),
        (By::Other(name), Names::Unseen) => heard_only(name.as_str()),
        (By::Other(name), Names::Seen) => view! { P "by" [name.as_str()] },
    };
    let (goes, over) = match *over {
        Over::Time(names) => (
            "first",
            vec![view! { P "when" [instant(said.at)] }, who(names)],
        ),
        Over::Name(names) => ("first", vec![who(names)]),
        Over::Nothing => ("next", Vec::new()),
    };
    let side = match said.by {
        By::Me(_) => "mine",
        By::Other(_) => "theirs",
    };
    let under = match mark {
        Mark::Quiet | Mark::StillTrying => reached
            .iter()
            .map(|words| view! { P "reached" [words.as_str()] })
            .collect(),
        Mark::Refused { words } => vec![refused(words), button(TRY_AGAIN, Go::Act(()))],
    };
    // The words stay the element they are, whatever comes over and under them.
    view! {
        Div "" {Class => format!("message {side} {goes}")} [
            view! { Div "over" [over] },
            view! { P "bubble" [said.words.as_str()] },
            view! { Div "under" [under] },
        ]
    }
}

/// What became of a message in the gallery.
#[derive(Clone, Copy)]
enum Fate {
    Kept,
    Late,
    Refused,
}

/// Messages in their order, each with its fate.
struct Sent;

impl Optic<Vec<(Message, Fate)>> for Sent {
    type Key = usize;
    type Focus = Message;
    fn keys(&self, a: &Vec<(Message, Fate)>) -> Vec<usize> {
        (0..a.len()).collect()
    }
    fn at<'a>(&self, a: &'a Vec<(Message, Fate)>, key: &usize) -> Option<&'a Message> {
        a.get(*key).map(|(message, _)| message)
    }
    fn mark<'a>(&self, a: &'a Vec<(Message, Fate)>, key: &usize, _now: u64) -> Mark<'a> {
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

/// A talk in each of its states, and the pages that hold one.
#[must_use]
pub(crate) fn catalogue() -> Vec<Catalogued> {
    // Of a past year, as the picture of `instant` is.
    const EVENING: i64 = 1_737_399_840_000;
    let drawn = |answered, told: &Vec<(Message, Fate)>| {
        talk(
            &Sent,
            told,
            answered,
            0,
            "No messages yet.",
            &(),
            |_, message, ()| message.clone(),
            |n| format!("message-{n}"),
            |_, ()| (),
        )
    };
    let said = |by: &By, minute: i64, words: &str, fate| {
        let at = Moment(EVENING + minute * 60_000);
        let (by, words) = (by.clone(), words.to_owned());
        (Message { by, at, words }, fate)
    };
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
    crate::catalogue::states(
        "talk",
        [
            ("loading", drawn(Answered::Waiting, &Vec::new())),
            ("two people", drawn(Answered::In, &dinner(Fate::Kept))),
            ("not saved yet", drawn(Answered::In, &late)),
            ("with them, and one not yet", drawn(Answered::In, &arrived)),
            ("refused", drawn(Answered::In, &dinner(Fate::Refused))),
            ("three people", drawn(Answered::In, &three)),
            ("a link and two lines", drawn(Answered::In, &long)),
            (
                "a page without a message",
                written(drawn(Answered::In, &Vec::new()), ""),
            ),
            (
                "a short talk under an act, on a page",
                written(
                    crate::column([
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
