//! The Talk page: a message is kept on the device and posted in one step, so "Send" is free again once the message is
//! kept, while the post goes on. Each message says how far it has got.

use std::collections::BTreeMap;

use components::{
    Answered, Back, Body, By, Field, Go, Heard, Keyed, Message, Reached, Write, page as shell, talk,
};
use partnames::gap::Mark;
use partnames::optic::Optic;
use prodrome_json::FromJson;
use prosopon::{Keeping, Never, Reply, Thing};
use viewtree::host::Hosted;
use viewtree::{Answer, Beside, Handle, Moment, Node, Program, Whose};

/// Where messages are posted.
const PATH: &str = "/talk";

/// The write of message `n` to the device, and its post. Each names the message, because an answer comes back as the ask.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Ask {
    Kept(u32),
    Posted(u32),
}

viewtree::kinded!(Ask: Kept, Posted);

/// When the page opened, in epoch ms, which is the time every message stands under.
#[derive(Debug, Clone, FromJson)]
pub struct Opening {
    now: u64,
}

#[derive(Debug, Clone)]
pub enum Msg {
    Typed(String),
    Send,
    Again(u32),
    Kept(u32, Keeping),
    Posted(u32, Posted),
}

/// What became of a post.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Posted {
    Sent,
    NotSent,
}

/// How far a message has got.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Way {
    /// The post has not answered, and the device has not refused to keep it.
    Sending,
    /// The device did not keep it, and the post has not answered.
    Unkept,
    Sent,
    Refused,
}

#[derive(Debug, Clone)]
struct Line {
    words: String,
    way: Way,
}

#[derive(Debug, Clone)]
pub struct Model {
    now: u64,
    draft: String,
    lines: BTreeMap<u32, Line>,
}

type Effect = prosopon::Effect<Ask, String, Never>;
type Slot = prosopon::Slot<Never, Ask, Never>;

pub struct Talk;

impl Program for Talk {
    type Model = Model;
    type Msg = Msg;
    type Effect = Effect;
    type Flags = Opening;
    type Slot = Slot;
    type Sub = Never;

    fn init(Opening { now }: Opening) -> (Model, Vec<Effect>) {
        let model = Model {
            now,
            draft: String::new(),
            lines: BTreeMap::new(),
        };
        (model, Vec::new())
    }

    fn update(model: &mut Model, msg: Msg) -> Vec<Effect> {
        match msg {
            Msg::Typed(words) => {
                model.draft = words;
                Vec::new()
            }
            Msg::Send if model.draft.trim().is_empty() => Vec::new(),
            Msg::Send => {
                let n = u32::try_from(model.lines.len()).unwrap_or(u32::MAX);
                let words = std::mem::take(&mut model.draft);
                let way = Way::Sending;
                model.lines.insert(
                    n,
                    Line {
                        words: words.clone(),
                        way,
                    },
                );
                send(n, words)
            }
            Msg::Again(n) => match model.lines.get_mut(&n) {
                Some(line) => {
                    line.way = Way::Sending;
                    send(n, line.words.clone())
                }
                None => Vec::new(),
            },
            Msg::Kept(n, keeping) => {
                if let Some(line) = model.lines.get_mut(&n) {
                    line.way = match (line.way, keeping) {
                        (Way::Sending, Keeping::NoRoom | Keeping::Barred) => Way::Unkept,
                        (way @ (Way::Sending | Way::Unkept | Way::Sent | Way::Refused), _) => way,
                    };
                }
                Vec::new()
            }
            Msg::Posted(n, posted) => {
                if let Some(line) = model.lines.get_mut(&n) {
                    line.way = match posted {
                        Posted::Sent => Way::Sent,
                        Posted::NotSent => Way::Refused,
                    };
                }
                Vec::new()
            }
        }
    }

    fn view(model: &Model) -> Node<Msg> {
        let said = talk(
            &Lines,
            &model.lines,
            Answered::In,
            0,
            "No messages yet.",
            &model.now,
            |_, line, now| Message {
                by: By::Me(match line.way {
                    Way::Sending => Reached::Further("Sending…".into()),
                    Way::Unkept => Reached::Further("Sending. Not kept on this device.".into()),
                    // A refused line's mark says it, and nothing is drawn from this.
                    Way::Sent | Way::Refused => Reached::Saved,
                }),
                at: Moment(i64::try_from(*now).unwrap_or(i64::MAX)),
                words: line.words.clone(),
            },
            |n| format!("line-{n}"),
            |n, ()| Msg::Again(*n),
        );
        let field = Field::new(
            "write",
            "Write a message",
            Keyed::Line { most: None },
            &model.draft,
        );
        let act = if model.draft.trim().is_empty() {
            Err("Write a message first".into())
        } else {
            Ok(Go::Act(Msg::Send))
        };
        let write = Write::new(&field, heard_in_field, "Send", act);
        shell("Talk", Back::Nowhere, Body::Writing(said, write))
    }
}

fn heard_in_field(heard: Heard) -> Msg {
    match heard {
        Heard::Typed(typed) => Msg::Typed(typed.0),
        Heard::Enter => Msg::Send,
        Heard::Escape => Msg::Typed(String::new()),
    }
}

/// The messages, in the order they were sent.
struct Lines;

impl Optic<BTreeMap<u32, Line>> for Lines {
    type Key = u32;
    type Focus = Line;
    fn keys(&self, lines: &BTreeMap<u32, Line>) -> Vec<u32> {
        lines.keys().copied().collect()
    }
    fn at<'a>(&self, lines: &'a BTreeMap<u32, Line>, n: &u32) -> Option<&'a Line> {
        lines.get(n)
    }
    fn mark<'a>(&self, lines: &'a BTreeMap<u32, Line>, n: &u32, _now: u64) -> Mark<'a> {
        match lines.get(n).map(|line| line.way) {
            Some(Way::Refused) => Mark::Refused { words: "Not sent." },
            Some(Way::Sending | Way::Unkept | Way::Sent) | None => Mark::Quiet,
        }
    }
}

/// Keeps message `n` as the person's and posts it, in one step: the press waits for the keep alone.
fn send(n: u32, words: String) -> Vec<Effect> {
    vec![
        Effect::Keep {
            ask: Ask::Kept(n),
            whose: Whose::Person,
            roots: vec![Thing::from(words.clone()).into()],
            instead: Vec::new(),
        },
        Effect::Post {
            ask: Ask::Posted(n),
            path: PATH.into(),
            body: words,
        },
    ]
}

fn heard(input: prosopon::Input<Never, Never, Ask, Never>) -> Option<Msg> {
    match input {
        prosopon::Input::Answered {
            ask: Ask::Posted(n),
            answer,
        } => Some(Msg::Posted(
            n,
            match answer {
                Answer::Done { .. } => Posted::Sent,
                Answer::Refused { .. } | Answer::Unreached => Posted::NotSent,
            },
        )),
        prosopon::Input::Moved { .. }
        | prosopon::Input::Answered {
            ask: Ask::Kept(_), ..
        }
        | prosopon::Input::Kept {
            ask: Ask::Posted(_),
            ..
        } => None,
        prosopon::Input::Kept {
            ask: Ask::Kept(n),
            keeping,
        } => Some(Msg::Kept(n, keeping)),
        prosopon::Input::Context(never)
        | prosopon::Input::Held { ask: never, .. }
        | prosopon::Input::Changed { ask: never, .. }
        | prosopon::Input::Heard { ask: never, .. }
        | prosopon::Input::Opened { ask: never }
        | prosopon::Input::Lost { ask: never } => match never {},
    }
}

impl Hosted for Talk {
    type Told = prosopon::Effect<Handle, String, Never>;
    fn told(effect: Effect, ask: impl FnMut(Slot) -> Handle) -> Self::Told {
        prosopon::told(effect, ask)
    }

    type Input = prosopon::Input<Never, Handle, Handle, Handle, Beside>;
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
