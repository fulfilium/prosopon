//! A board in a station: notices, which are held, calls, which are a stream, the minute, a light that blinks until
//! somebody presses the space bar, and how many calls were pinned on this device. No page of this repository listens to
//! all of these, so the board does. Its server changes by itself.

use std::collections::{BTreeMap, BTreeSet};

use prosopon::{Device, Effect, Input, Never, Reply, Slot, Thing, sub};
use serde::Serialize;
use serde_json::from_slice;
use simulator::{Deed, Frame, Mail, Model, Pushed, Reads, World};
use viewtree::host::Hosted;
use viewtree::kit::Reading;
use viewtree::{Answer, Beside, Handle, Node, Program, Text, Whose};

const MINUTE: i64 = 60_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Held {
    Notices,
    Pinned,
}

viewtree::kinded!(Held: Notices, Pinned);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Asked {
    Minute(i64),
    Blink,
    Pinned,
}

viewtree::kinded!(Asked: Minute, Blink, Pinned);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Hears {
    Calls,
    Keys,
}

viewtree::kinded!(Hears: Calls, Keys);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub enum Key {
    Space,
}

/// How many things this device holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Count;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Light {
    Blinks { times: u32 },
    Still,
}

#[derive(Debug, Clone)]
pub struct Seen {
    pub minute: i64,
    pub light: Light,
    pub pinned: usize,
    notices: Vec<String>,
    calls: BTreeMap<usize, String>,
}

#[derive(Debug, Clone)]
pub enum Msg {
    Notices(Vec<String>),
    Pinned(usize),
    Call(usize, String),
    Minute,
    Blinked,
    Space,
    Pin(&'static str),
}

pub struct Board;

impl Program for Board {
    type Model = Seen;
    type Msg = Msg;
    type Effect = Effect<Asked, Never, Never>;
    type Flags = i64;
    type Slot = Slot<Held, Asked, Hears>;
    type Sub = prosopon::Sub<Count, Key, String>;

    fn init(now: i64) -> (Seen, Vec<Self::Effect>) {
        let seen = Seen {
            minute: now / MINUTE,
            light: Light::Blinks { times: 0 },
            pinned: 0,
            notices: Vec::new(),
            calls: BTreeMap::new(),
        };
        (seen, Vec::new())
    }

    fn update(seen: &mut Seen, msg: Msg) -> Vec<Self::Effect> {
        match msg {
            Msg::Notices(notices) => seen.notices = notices,
            Msg::Pinned(pinned) => seen.pinned = pinned,
            Msg::Call(id, words) => {
                seen.calls.insert(id, words);
            }
            Msg::Minute => seen.minute += 1,
            Msg::Blinked => {
                seen.light = match seen.light {
                    Light::Blinks { times } => Light::Blinks { times: times + 1 },
                    Light::Still => Light::Still,
                }
            }
            Msg::Space => seen.light = Light::Still,
            Msg::Pin(words) => {
                return vec![Effect::Keep {
                    ask: Asked::Pinned,
                    whose: Whose::Person,
                    roots: vec![Thing::from(words.to_owned()).into()],
                    instead: Vec::new(),
                }];
            }
        }
        Vec::new()
    }

    fn view(seen: &Seen) -> Node<Msg> {
        components::label(format!("{seen:?}"))
    }

    fn subscriptions(seen: &Seen) -> viewtree::Subs<Self::Slot, Self::Sub> {
        let next = seen.minute + 1;
        let blinks = match seen.light {
            Light::Blinks { .. } => Some(sub::frames(Asked::Blink)),
            Light::Still => None,
        };
        [
            sub::hold(Held::Notices, "/notices".to_owned()),
            sub::watch(Held::Pinned, Count),
            sub::stream(Hears::Calls, "/calls".to_owned()),
            sub::keys(Hears::Keys, BTreeSet::from([Key::Space])),
            sub::at(Asked::Minute(next), next * MINUTE),
        ]
        .into_iter()
        .chain(blinks)
        .fold(viewtree::Subs::new(), |subs, (slot, sub)| {
            subs.with(slot, sub)
        })
    }
}

fn heard(input: Input<Never, Held, Asked, Hears>) -> Option<Msg> {
    match input {
        Input::Held {
            ask,
            reading: Reading::Val {
                v: Answer::Done { body },
            },
            ..
        } => match ask {
            Held::Notices => from_slice(body.bytes()).ok().map(Msg::Notices),
            Held::Pinned => from_slice(body.bytes()).ok().map(Msg::Pinned),
        },
        Input::Answered { ask, .. } => match ask {
            Asked::Minute(_) => Some(Msg::Minute),
            Asked::Blink => Some(Msg::Blinked),
            Asked::Pinned => None,
        },
        Input::Heard { ask, frame, id, .. } => match ask {
            Hears::Calls => Some(Msg::Call(id.parse().ok()?, frame)),
            Hears::Keys => Some(Msg::Space),
        },
        Input::Held { .. }
        | Input::Kept { .. }
        | Input::Moved { .. }
        | Input::Changed { .. }
        | Input::Opened { .. }
        | Input::Lost { .. } => None,
        Input::Context(never) => match never {},
    }
}

impl Hosted for Board {
    type Told = Effect<Handle, Never, Never>;
    fn told(
        effect: Effect<Asked, Never, Never>,
        ask: impl FnMut(Self::Slot) -> Handle,
    ) -> Self::Told {
        prosopon::told(effect, ask)
    }

    type Input = Input<Never, Handle, Handle, Handle, Beside>;
    fn input(input: Self::Input, ask: impl FnOnce(Handle) -> Option<Self::Slot>) -> Option<Msg> {
        input.resolve(ask).and_then(|input| heard(input.bare()))
    }

    type Reply = Reply<Handle, Handle>;
    fn reply(
        reply: Self::Reply,
        text: Vec<u8>,
        ask: impl FnOnce(Handle) -> Option<Self::Slot>,
    ) -> Option<Msg> {
        reply.resolve(ask).and_then(|reply| heard(reply.with(text)))
    }
}

/// Two boards on one device, and one elsewhere.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Who {
    Hall,
    Door,
    Street,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Do {
    Space,
    Pin(&'static str),
}

/// What the staff do, who have no page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Staff {
    PutUp(&'static str),
    Calls(&'static str),
}

/// The server: all that the staff put up and called.
#[derive(Debug, Clone, Default)]
pub struct Station {
    notices: Vec<&'static str>,
    calls: Vec<&'static str>,
}

impl World for Station {
    type Page = Board;
    type Hears = <Board as Program>::Sub;
    type Who = Who;
    type Act = Do;
    type Event = Staff;

    fn mail(&self, _: Who, _: &str, way: &Never) -> Mail<String> {
        match *way {}
    }

    fn flags(&self, _: Who, _: &Device, now: i64) -> String {
        now.to_string()
    }

    fn acts(&self, _: Who, act: &Do) -> Vec<Deed<Msg, Key>> {
        vec![match act {
            Do::Space => Deed::Presses(Key::Space),
            Do::Pin(words) => Deed::Tells(Msg::Pin(words)),
        }]
    }

    fn device(&self, who: Who) -> Who {
        match who {
            Who::Hall | Who::Door => Who::Hall,
            Who::Street => Who::Street,
        }
    }

    fn read(&self, _: Who, _: &str) -> Answer {
        Answer::Done {
            body: Text::printed(&self.notices),
        }
    }

    fn happens(&mut self, _: i64, event: Staff) -> Vec<Pushed<Who, String>> {
        match event {
            Staff::PutUp(words) => {
                self.notices.push(words);
                Vec::new()
            }
            Staff::Calls(words) => {
                self.calls.push(words);
                [Who::Hall, Who::Door, Who::Street]
                    .into_iter()
                    .map(|to| Pushed {
                        to,
                        from: "/calls".to_owned(),
                        frame: Frame {
                            id: self.calls.len().to_string(),
                            words: words.to_owned(),
                        },
                    })
                    .collect()
            }
        }
    }

    fn missed(&self, _: Who, _: &String, after: &str) -> Vec<Frame> {
        (1..)
            .zip(&self.calls)
            .skip(after.parse().unwrap_or(0))
            .map(|(id, words): (usize, _)| Frame {
                id: id.to_string(),
                words: (*words).to_owned(),
            })
            .collect()
    }

    fn local(&self, _: Who, Count: &Count, held: &Device) -> Answer {
        Answer::Done {
            body: Text::printed(&held.things().len()),
        }
    }
}

/// Everything the staff did that the board knows, each by which it was.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Fact {
    Notice(usize, String),
    Call(usize, String),
}

impl Reads for Station {
    type Fact = Fact;
    type Reading = (Vec<String>, Vec<String>);

    fn facts(&self, seen: &Model<Self>) -> BTreeSet<Fact> {
        let notices = (0..).zip(seen.notices.iter().cloned());
        let calls = seen.calls.iter();
        notices
            .map(|(n, words)| Fact::Notice(n, words))
            .chain(calls.map(|(n, words)| Fact::Call(*n, words.clone())))
            .collect()
    }

    fn reads(&self, seen: &Model<Self>) -> Self::Reading {
        (seen.notices.clone(), seen.calls.values().cloned().collect())
    }

    fn meaning(&self, _: Who, facts: &BTreeSet<Fact>, _: &[Thing]) -> Self::Reading {
        let (mut notices, mut calls) = (Vec::new(), Vec::new());
        for fact in facts {
            match fact {
                Fact::Notice(_, words) => notices.push(words.clone()),
                Fact::Call(_, words) => calls.push(words.clone()),
            }
        }
        (notices, calls)
    }
}
