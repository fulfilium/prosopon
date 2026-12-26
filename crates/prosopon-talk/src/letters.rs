//! A page on which Ada and Bo write to each other, each from their own device. What they wrote is kept on the device and
//! goes to the other as signed letters, through a server that keeps nothing: it hands a letter to whoever listens now.
//!
//! A letter can be lost, can arrive twice and can arrive late. Each side says what it has whenever its stream opens, and
//! again some seconds after a letter did not get to the server, and the other side answers with what is missing. Some
//! seconds after a letter came, a side that still misses something asks for it: a late letter can say that the other
//! has what it lost since. It looks in the same way after another page of its device kept something, because that page
//! may have been closed before its letter got to the server.

use components::{Answered, Back, Body, By, Field, Go, Heard, Keyed, Message, Reached, Write};
use components::{label, page, talk};
use prodrome::declared::{Declaration, Declared};
use prodrome::event::Hash;
use prodrome::exchange::Letter;
use prodrome::literal::ProdromeError;
use prodrome::sign::PublicKey;
use prodrome_json::FromJson;
use prosopon::{Device, Input, Keeping, Never, Reply, Thing, sub};
use prosopon_store::signed::{self, Shelf};
use std::collections::{BTreeMap, BTreeSet};
use viewtree::host::Hosted;
use viewtree::optic::All;
use viewtree::state::ObjectKey;
use viewtree::{Answer, Beside, Handle, Node, Program, Whose};

use crate::LIMIT;
use crate::pair::{Has, Pair, Said, Side, messages, said};

/// How long the page waits before it writes again to a server that did not take a letter, and before it looks whether
/// what came left something open.
const REST: u32 = 5_000;

/// Whose page this is, the seeds of the root's key, of Ada's and of Bo's, and what the device holds.
#[derive(Debug, Clone, FromJson)]
pub struct Opening {
    who: Side,
    seeds: [String; 3],
    device: Device,
}

/// The names of what the page asks once. Each carries what its answer is about.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Ask {
    /// What time it is, for these words.
    Time(String),
    Kept(Vec<Thing>),
    Posted,
    Rested,
}

viewtree::kinded!(Ask: Time, Kept, Posted, Rested);

/// The names of what the page listens to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Hears {
    Letters,
    Device,
}

viewtree::kinded!(Hears: Letters, Device);

#[derive(Debug, Clone)]
pub enum Msg {
    Typed(String),
    Send,
    /// These words were sent at this time, in epoch ms.
    Timed(String, i64),
    /// The device was to keep these, and answered this.
    Kept(Vec<Thing>, Keeping),
    /// Another page keeps these on this device.
    Came(Vec<Thing>),
    /// A letter from the other side.
    Letter(String),
    Opened,
    Lost,
    /// The server did not take a letter.
    Unsent,
    Rested,
    /// A message has nothing to tap here.
    Tapped,
}

/// How the page and the server stand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Line {
    /// The stream is open.
    Open,
    /// The stream is open, something came, from the other side or from another page of this device, and the page waits
    /// to see whether one side still misses something.
    Settling,
    /// The stream is open, but the server did not take a letter, and the page waits to write again.
    Resting,
    /// There is no stream. All that did not get there goes again when it opens.
    Lost,
}

#[derive(Clone)]
pub struct Desk {
    who: Side,
    schema: Declaration,
    root: PublicKey,
    shelf: Shelf<Declared>,
    /// What the device last answered.
    keeping: Keeping,
    line: Line,
    draft: String,
}

type Effect = prosopon::Effect<Ask, String, Never>;
type Slot = prosopon::Slot<Never, Ask, Hears>;
type Sub = prosopon::Sub<Never, Never, String>;

/// Where letters to `side` are posted, and where `side` hears them.
#[must_use]
pub fn path(side: Side) -> String {
    format!("/letters/{}", side.name())
}

impl Desk {
    fn new(Opening { who, seeds, device }: Opening) -> Result<Self, ProdromeError> {
        let pair = Pair::new(&seeds)?;
        let mut shelf = pair.shelf(who, pair.first.clone());
        shelf.join(device.things());
        let keeping = match device {
            Device::Lasting { .. } | Device::Clearable { .. } => Keeping::Kept,
            Device::Barred => Keeping::Barred,
        };
        Ok(Self {
            who,
            schema: pair.schema,
            root: pair.root,
            shelf,
            keeping,
            line: Line::Lost,
            draft: String::new(),
        })
    }

    /// The messages this page has, by when each was written.
    ///
    /// # Errors
    /// None on objects that were read from their texts: no object rests on itself.
    pub fn messages(&self) -> Result<BTreeMap<(i64, Hash), Said>, ProdromeError> {
        messages(&self.schema, &self.root, &self.shelf)
    }

    /// Whose page this is.
    #[must_use]
    pub const fn who(&self) -> Side {
        self.who
    }

    /// How `said` reads here. It speaks of the device only when the device refused a message that nobody else has.
    #[must_use]
    pub fn message(&self, said: &Said) -> Message {
        let by = if said.by == self.who {
            By::Me(match self.keeping {
                Keeping::NoRoom | Keeping::Barred if only_here(said) => {
                    Reached::Further("Not kept on this device.".into())
                }
                Keeping::Kept | Keeping::NoRoom | Keeping::Barred => Reached::Saved,
            })
        } else {
            By::Other(said.by.name().to_owned())
        };
        Message {
            by,
            at: said.at,
            words: said.words.clone(),
        }
    }

    fn write(&mut self, words: &str, at: i64) -> Result<Vec<Effect>, ProdromeError> {
        let (by, n) = (self.who, self.shelf.held().objects().len());
        let id = format!("{at} {} {n}", by.name());
        let written = self.shelf.seal(said(&self.schema, &id, at, by, words)?)?;
        let letters = self.shelf.tell(&written)?;
        Ok(self.keep(Whose::Person).chain(self.post(letters)).collect())
    }

    /// Everything the device does not have yet, to be kept.
    fn keep(&self, whose: Whose) -> impl Iterator<Item = Effect> + use<> {
        let things = self.shelf.unkept();
        (!things.is_empty())
            .then(|| Effect::Keep {
                roots: things.iter().cloned().map(Into::into).collect(),
                ask: Ask::Kept(things),
                whose,
                instead: Vec::new(),
            })
            .into_iter()
    }

    fn post(&self, letters: signed::Letters) -> impl Iterator<Item = Effect> + use<> {
        let path = path(self.who.other());
        letters.into_values().map(move |letter| Effect::Post {
            ask: Ask::Posted,
            path: path.clone(),
            body: letter.print(),
        })
    }

    /// The page waits as `line` says, if its stream is open. One wait does for all that happens while it lasts.
    fn rest(&mut self, line: Line) -> Option<Effect> {
        match self.line {
            Line::Open => {
                self.line = line;
                Some(Effect::Timer {
                    ask: Ask::Rested,
                    after: REST,
                })
            }
            Line::Settling => {
                self.line = line;
                None
            }
            Line::Resting | Line::Lost => None,
        }
    }

    fn greet(&mut self) -> Result<Vec<Effect>, ProdromeError> {
        self.line = Line::Open;
        let letters = self.shelf.greet(LIMIT)?;
        Ok(self.post(letters).collect())
    }

    fn after(&mut self, msg: Msg) -> Result<Vec<Effect>, ProdromeError> {
        match msg {
            Msg::Typed(words) => {
                self.draft = words;
                Ok(Vec::new())
            }
            Msg::Send if self.draft.trim().is_empty() => Ok(Vec::new()),
            Msg::Send => Ok(vec![Effect::Timer {
                ask: Ask::Time(std::mem::take(&mut self.draft)),
                after: 0,
            }]),
            Msg::Timed(words, at) => self.write(&words, at),
            Msg::Kept(things, keeping) => {
                self.keeping = keeping;
                match keeping {
                    Keeping::Kept => self.shelf.kept(&things),
                    Keeping::NoRoom | Keeping::Barred => {}
                }
                Ok(Vec::new())
            }
            Msg::Came(things) => {
                self.shelf.join(&things);
                Ok(self.rest(Line::Settling).into_iter().collect())
            }
            Msg::Letter(letter) => {
                // A text that is no letter says nothing.
                let Ok(letter) = Letter::parse(&letter) else {
                    return Ok(Vec::new());
                };
                let answers = self.shelf.exchange([letter], LIMIT)?;
                let rest = self.rest(Line::Settling);
                Ok(self
                    .keep(Whose::Outside)
                    .chain(self.post(answers))
                    .chain(rest)
                    .collect())
            }
            Msg::Opened => self.greet(),
            Msg::Lost => {
                self.line = Line::Lost;
                Ok(Vec::new())
            }
            Msg::Unsent => Ok(self.rest(Line::Resting).into_iter().collect()),
            Msg::Rested => match self.line {
                Line::Resting => self.greet(),
                Line::Settling => {
                    self.line = Line::Open;
                    let letters = self.shelf.due(LIMIT)?;
                    Ok(self.post(letters).collect())
                }
                Line::Open | Line::Lost => Ok(Vec::new()),
            },
            Msg::Tapped => Ok(Vec::new()),
        }
    }

    fn drawn(&self) -> Result<Node<Msg>, ProdromeError> {
        let said = talk(
            &All::new(),
            &self.messages()?,
            Answered::In,
            0,
            "No messages yet.",
            self,
            |_, said, desk| desk.message(said),
            |(_, name)| name.to_hex(),
            |_, ()| Msg::Tapped,
        );
        let field = Field::new(
            "write",
            "Write a message",
            Keyed::Line { most: None },
            &self.draft,
        );
        let act = if self.draft.trim().is_empty() {
            Err("Write a message first".into())
        } else {
            Ok(Go::Act(Msg::Send))
        };
        let write = Write::new(&field, heard_in_field, "Send", act);
        let title = format!("With {}", self.who.other().name());
        Ok(page(title, Back::Nowhere, Body::Writing(said, write)))
    }
}

/// Neither the device nor the other side has `said`, so it is gone when the page closes.
fn only_here(said: &Said) -> bool {
    (said.kept, said.reached) == (Has::NotYet, Has::NotYet)
}

fn heard_in_field(heard: Heard) -> Msg {
    match heard {
        Heard::Typed(typed) => Msg::Typed(typed.0),
        Heard::Enter => Msg::Send,
        Heard::Escape => Msg::Typed(String::new()),
    }
}

/// The program.
pub struct Letters;

impl Program for Letters {
    type Model = Result<Desk, ProdromeError>;
    type Msg = Msg;
    type Effect = Effect;
    type Flags = Opening;
    type Slot = Slot;
    type Sub = Sub;

    fn init(opening: Opening) -> (Self::Model, Vec<Effect>) {
        (Desk::new(opening), Vec::new())
    }

    fn update(model: &mut Self::Model, msg: Msg) -> Vec<Effect> {
        match model.as_mut().map(|desk| desk.after(msg)) {
            Ok(Ok(effects)) => effects,
            Ok(Err(error)) => {
                *model = Err(error);
                Vec::new()
            }
            Err(_) => Vec::new(),
        }
    }

    /// The person's own messages that would be gone with the page.
    fn unanswered(model: &Self::Model) -> BTreeSet<ObjectKey> {
        let Ok(desk) = model else {
            return BTreeSet::new();
        };
        let messages = desk.messages().unwrap_or_default();
        messages
            .into_iter()
            .filter(|(_, said)| said.by == desk.who && only_here(said))
            .map(|((_, name), _)| ObjectKey(name.to_hex()))
            .collect()
    }

    fn view(model: &Self::Model) -> Node<Msg> {
        match model.as_ref().map(Desk::drawn) {
            Ok(Ok(page)) => page,
            Ok(Err(error)) => label(error.to_string()),
            Err(error) => label(error.to_string()),
        }
    }

    fn subscriptions(model: &Self::Model) -> viewtree::Subs<Slot, Sub> {
        let subs = viewtree::Subs::new();
        match model {
            Ok(desk) => [
                sub::stream(Hears::Letters, path(desk.who)),
                sub::device(Hears::Device),
            ]
            .into_iter()
            .fold(subs, |subs, (slot, sub)| subs.with(slot, sub)),
            Err(_) => subs,
        }
    }
}

fn heard(input: Input<Never, Never, Ask, Hears>) -> Option<Msg> {
    match input {
        Input::Answered { ask, answer } => match (ask, answer) {
            (Ask::Time(words), Answer::Done { body }) => {
                let at = std::str::from_utf8(body.bytes()).ok()?;
                Some(Msg::Timed(words, at.parse().ok()?))
            }
            (Ask::Rested, Answer::Done { .. }) => Some(Msg::Rested),
            (Ask::Posted, Answer::Refused { .. } | Answer::Unreached) => Some(Msg::Unsent),
            (Ask::Posted, Answer::Done { .. })
            | (Ask::Time(_) | Ask::Rested, Answer::Refused { .. } | Answer::Unreached)
            | (Ask::Kept(_), _) => None,
        },
        Input::Kept {
            ask: Ask::Kept(things),
            keeping,
        } => Some(Msg::Kept(things, keeping)),
        Input::Kept {
            ask: Ask::Time(_) | Ask::Posted | Ask::Rested,
            ..
        }
        | Input::Moved { .. } => None,
        Input::Changed { things, .. } => Some(Msg::Came(things)),
        Input::Heard { frame, .. } => Some(Msg::Letter(frame)),
        Input::Opened { .. } => Some(Msg::Opened),
        Input::Lost { .. } => Some(Msg::Lost),
        Input::Context(never) | Input::Held { ask: never, .. } => match never {},
    }
}

impl Hosted for Letters {
    type Told = prosopon::Effect<Handle, String, Never>;
    fn told(effect: Effect, ask: impl FnMut(Slot) -> Handle) -> Self::Told {
        prosopon::told(effect, ask)
    }

    type Input = Input<Never, Handle, Handle, Handle, Beside>;
    fn input(input: Self::Input, ask: impl FnOnce(Handle) -> Option<Slot>) -> Option<Msg> {
        input.resolve(ask).and_then(|i| heard(i.bare()))
    }

    type Reply = Reply<Handle, Handle>;
    fn reply(
        reply: Self::Reply,
        text: Vec<u8>,
        ask: impl FnOnce(Handle) -> Option<Slot>,
    ) -> Option<Msg> {
        reply.resolve(ask).and_then(|r| heard(r.with(text)))
    }
}
