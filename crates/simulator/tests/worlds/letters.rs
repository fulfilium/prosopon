//! Ada and Bo, who write to each other on the page of `prosopon_talk::letters`. The server hands a letter to whoever
//! listens to it now, and keeps nothing.

use std::collections::{BTreeMap, BTreeSet};

use components::{By, Message, Reached};
use prodrome::event::Hash;
use prosopon::{Device, Never, Thing};
use prosopon_talk::letters::{Letters, Msg, message, path};
use prosopon_talk::pair::{Has, Side};
use serde::Serialize;
use serde_json::json;
use simulator::{Deed, Frame, Pushed, Reads, Request, Served, World};
use viewtree::{Answer, Moment, Program, Text};

/// `AdaToo` is Ada in a second tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub enum Who {
    Ada,
    AdaToo,
    Bo,
}

impl Who {
    pub const fn side(self) -> Side {
        match self {
            Who::Ada | Who::AdaToo => Side::Ada,
            Who::Bo => Side::Bo,
        }
    }
}

/// The person writes these words and sends them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Write(pub &'static str);

/// The server, which has no state.
#[derive(Debug, Clone, Copy)]
pub struct Relay;

impl World for Relay {
    type Page = Letters;
    type Who = Who;
    type Act = Write;
    type Event = Never;

    fn flags(&self, who: Who, held: &Device, _: i64) -> String {
        let seeds = ["a", "b", "c"].map(|seed| seed.repeat(64));
        json!({ "who": who.side(), "seeds": seeds, "device": held }).to_string()
    }

    fn acts(&self, _: Who, Write(words): &Write) -> Vec<Deed<Msg, Never>> {
        vec![
            Deed::Tells(Msg::Typed((*words).to_owned())),
            Deed::Tells(Msg::Send),
        ]
    }

    fn device(&self, who: Who) -> Who {
        match who {
            Who::Ada | Who::AdaToo => Who::Ada,
            Who::Bo => Who::Bo,
        }
    }

    fn serve(&mut self, _: Who, _: i64, request: Request<String, Never>) -> Served<Who, String> {
        match request {
            Request::Post { path: to, body } => Served {
                answer: Answer::Done {
                    body: Text::printed(&()),
                },
                pushed: [Who::Ada, Who::AdaToo, Who::Bo]
                    .into_iter()
                    .filter(|who| path(who.side()) == to)
                    .map(|who| Pushed {
                        to: who,
                        from: to.clone(),
                        frame: Frame {
                            id: String::new(),
                            words: body.clone(),
                        },
                    })
                    .collect(),
            },
            Request::Own(never) => match never {},
        }
    }

    fn happens(&mut self, _: i64, event: Never) -> Vec<Pushed<Who, String>> {
        match event {}
    }
}

/// Something that is true of a message from when it happened on. A message is named by the name of its object.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Fact {
    Said {
        at: i64,
        name: String,
        by: Side,
        words: String,
    },
    /// The side has the message, and the one who knows it was told so by them.
    Has(String, Side),
}

impl Reads for Relay {
    type Fact = Fact;
    type Reading = Vec<Message>;

    fn facts(&self, model: &<Letters as Program>::Model) -> BTreeSet<Fact> {
        let desk = model.as_ref().expect("the seeds are three keys");
        let mut facts = BTreeSet::new();
        for ((at, name), said) in desk.messages().expect("the objects are read") {
            let name = name.to_hex();
            facts.insert(Fact::Has(name.clone(), desk.who()));
            if said.reached == Has::It {
                facts.insert(Fact::Has(name.clone(), desk.who().other()));
            }
            facts.insert(Fact::Said {
                at,
                name,
                by: said.by,
                words: said.words,
            });
        }
        facts
    }

    fn reads(&self, model: &<Letters as Program>::Model) -> Vec<Message> {
        let desk = model.as_ref().expect("the seeds are three keys");
        let messages: BTreeMap<_, _> = desk.messages().expect("the objects are read");
        messages
            .values()
            .map(|said| message(desk.who(), said))
            .collect()
    }

    fn meaning(&self, who: Who, facts: &BTreeSet<Fact>, things: &[Thing]) -> Vec<Message> {
        let me = who.side();
        let kept: BTreeSet<String> = things
            .iter()
            .map(|thing| Hash::of_bytes(thing.bytes()).to_hex())
            .collect();
        facts
            .iter()
            .filter_map(|fact| match fact {
                Fact::Said {
                    at,
                    name,
                    by,
                    words,
                } => Some((at, name, *by, words)),
                Fact::Has(..) => None,
            })
            .map(|(at, name, by, words)| Message {
                by: if by != me {
                    By::Other(by.name().to_owned())
                } else if kept.contains(name)
                    || facts.contains(&Fact::Has(name.clone(), me.other()))
                {
                    By::Me(Reached::Saved)
                } else {
                    By::Me(Reached::Further("Not kept on this device.".to_owned()))
                },
                at: Moment(*at),
                words: words.clone(),
            })
            .collect()
    }
}
