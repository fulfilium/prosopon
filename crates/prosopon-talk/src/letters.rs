//! A page on which Ada and Bo write to each other, each from their own device. What they wrote is kept on the device and
//! goes to the other as signed letters, through a server that keeps nothing: it hands a letter to whoever listens now.
//! The library's page of shared state keeps, sends and sends again.

use components::{Answered, Back, Body, By, Field, Go, Heard, Keyed, Reached, Tap, Write};
use components::{page, talk};
use prodrome::sign::PublicKey;
use prodrome_json::FromJson;
use prosopon::{Device, Input, Line, Never, Reply};
use prosopon_store::people::{People, person};
use prosopon_store::proof::Signed;
use prosopon_store::run::Run;
use prosopon_store::shelf::Shelf;
use viewtree::optic::All;
use viewtree::page::{Expresses, HostedPage, Writing};
use viewtree::replica::{Computes, Store as _};
use viewtree::state::{Holder, Known, Set, Update};
use viewtree::{Answer, Beside, Handle, Node, Parts};

use crate::pair::{Message, Pair, Said, Side, words};

/// Whose page this is, the keys of Ada's device and of Bo's, and what the device holds.
#[derive(FromJson)]
struct Seed {
    who: Side,
    /// The name of this opening of the page.
    run: Run,
    keys: [String; 2],
    device: Device,
}

/// How the host opens the page.
#[derive(FromJson)]
#[serde(try_from = "Seed")]
pub struct Opening {
    who: Side,
    shelf: Shelf<Said, Signed, People>,
}

impl TryFrom<Seed> for Opening {
    type Error = String;
    fn try_from(
        Seed {
            who,
            run,
            keys: [ada, bo],
            device,
        }: Seed,
    ) -> Result<Self, String> {
        let key = |hex| PublicKey::new(hex).map_err(words);
        let pair = Pair::new([key(ada)?, key(bo)?])?;
        let mut shelf = pair.shelf(who, run, pair.first()?)?;
        let things = device.things().to_vec();
        shelf.join(&Holder::Device, &Line::Opened { things })?;
        Ok(Self { who, shelf })
    }
}

/// What the page is made of.
#[derive(Parts)]
#[store(Shelf<Said, Signed, People>)]
#[expect(dead_code, reason = "a struct of parts is never a value")]
pub struct State {
    #[place(shared = "talk")]
    said: Said,
    /// The name of the other of the two.
    #[place(view)]
    with: Set<String>,
    #[place(view)]
    draft: Set<String>,
    /// The time of the last message, in epoch ms.
    #[place(view)]
    now: Set<u64>,
}

/// The names of what the page asks once. Each carries what its answer is about.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Ask {
    /// What time it is, for these words.
    Time(String),
}

viewtree::kinded!(Ask: Time);

#[derive(Debug, Clone)]
pub enum Act {
    Opens(Side),
    Typed(String),
    Send,
    /// These words were sent at this time, in epoch ms.
    Timed(String, u64),
    /// A message has nothing to tap here.
    Tapped,
}

type Effect = prosopon::Effect<Ask, Never, Never>;

/// Which of the two, whose keys these are, holds the store as `holder`. The host carries a letter to that person.
#[must_use]
pub fn whose(holder: &Holder, [ada, bo]: &[PublicKey; 2]) -> Option<Side> {
    let sides = [(Side::Ada, ada), (Side::Bo, bo)];
    let found = sides.into_iter().find(|(_, key)| person(key) == *holder);
    found.map(|(side, _)| side)
}

/// The page.
pub struct Letters;

impl Expresses for Letters {
    type State = State;
    type Act = Act;
    type Effect = Effect;
    type Flags = Opening;

    fn page() -> Writing<State, Act, Effect, Opening> {
        Writing {
            init: |opening| (vec![Act::Opens(opening.who)], Vec::new()),
            act,
            view,
            replica: |opening| StateReplica {
                store: opening.shelf.clone(),
                said: Computes::tab(),
            },
            now: |known| known.now.value,
        }
    }
}

fn act(known: &Known<State>, act: Act) -> (Update<State>, Vec<Effect>) {
    match act {
        Act::Opens(who) => (State::with(who.other().name().to_owned()), Vec::new()),
        Act::Typed(words) => (State::draft(words), Vec::new()),
        Act::Send if known.draft.value.trim().is_empty() => (Update::none(), Vec::new()),
        Act::Send => {
            let ask = Ask::Time(known.draft.value.clone());
            let time = Effect::Timer { ask, after: 0 };
            (State::draft(String::new()), vec![time])
        }
        Act::Timed(words, at) => {
            let id = format!("{at} {} to {}", known.said.value.len(), known.with.value);
            (State::now(at).then(State::said((id, words))), Vec::new())
        }
        Act::Tapped => (Update::none(), Vec::new()),
    }
}

fn view(known: &Known<State>) -> Node<Act> {
    let (with, draft) = (&known.with.value, &known.draft.value);
    let said = talk(
        &All::new(),
        &known.said.value,
        Answered::In,
        0,
        "No messages yet.",
        with,
        row,
        |(_, name)| name.to_hex(),
        |_, Tap::Again| Act::Tapped,
    );
    let field = Field::new(
        "write",
        "Write a message",
        Keyed::Line { most: None },
        draft,
    );
    let send = if draft.trim().is_empty() {
        Err("Write a message first".into())
    } else {
        Ok(Go::Act(Act::Send))
    };
    let write = Write::new(&field, heard_in_field, "Send", send);
    page(
        format!("With {with}"),
        Back::Nowhere,
        Body::Writing(said, write),
    )
}

/// How a message reads to the one who writes to `with`.
#[must_use]
pub fn row<K>(_: &K, message: &Message, with: &String) -> components::Message {
    let by = if message.by.name() == with {
        By::Other(with.clone())
    } else {
        By::Me(Reached::Saved)
    };
    components::Message {
        by,
        at: message.at,
        said: message.words.clone(),
    }
}

fn heard_in_field(heard: Heard) -> Act {
    match heard {
        Heard::Typed(typed) => Act::Typed(typed.0),
        Heard::Enter => Act::Send,
        Heard::Escape => Act::Typed(String::new()),
    }
}

/// Only the answer of the clock says anything to this page.
fn heard(input: Input<Never, Never, Ask, Never>) -> Option<Act> {
    match input {
        Input::Answered {
            ask: Ask::Time(words),
            answer: Answer::Done { body },
        } => {
            let at = std::str::from_utf8(body.bytes()).ok()?;
            Some(Act::Timed(words, at.parse().ok()?))
        }
        Input::Answered {
            answer: Answer::Refused { .. } | Answer::Unreached,
            ..
        }
        | Input::Kept { .. }
        | Input::Moved { .. } => None,
        Input::Context(never)
        | Input::Held { ask: never, .. }
        | Input::Changed { ask: never, .. }
        | Input::Heard { ask: never, .. }
        | Input::Opened { ask: never }
        | Input::Lost { ask: never } => match never {},
    }
}

impl HostedPage for Letters {
    type Told = prosopon::Effect<Handle, Never, Never>;
    fn told(effect: Effect, ask: impl FnMut(Ask) -> Handle) -> Self::Told {
        effect.map(ask)
    }

    type Input = Input<Never, Handle, Handle, Handle, Beside>;
    fn input(input: Self::Input, ask: impl FnOnce(Handle) -> Option<Ask>) -> Option<Act> {
        input
            .resolve(|h| ask(h).map(prosopon::Slot::<Never, Ask, Never>::Asked))
            .and_then(|i| heard(i.bare()))
    }

    type Reply = Reply<Handle, Handle>;
    fn reply(
        reply: Self::Reply,
        text: Vec<u8>,
        ask: impl FnOnce(Handle) -> Option<Ask>,
    ) -> Option<Act> {
        reply
            .resolve(|h| ask(h).map(prosopon::Slot::<Never, Ask, Never>::Asked))
            .and_then(|r| heard(r.with(text)))
    }
}
