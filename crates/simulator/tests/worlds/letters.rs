//! Ada and Bo, who write to each other on the page of `prosopon_talk::letters`. The server hands a letter to whoever
//! listens to it now, and keeps nothing.

use std::collections::BTreeSet;

use components::{By, Message, Reached};
use prosopon::{Device, Given, Never, Thing, Unsigned};
use prosopon_talk::letters::{Act, Letters, State, row, whose};
use prosopon_talk::pair::Side;
use serde::Serialize;
use serde_json::json;
use simulator::{Deed, Frame, Mail, Pushed, Reads, Request, Served, World};
use viewtree::live::{Live, Source};
use viewtree::page::{Msg, Paged};
use viewtree::state::{Holder, Known};
use viewtree::{Answer, Moment, Text};

use super::keys::{keys, signed};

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

/// Where the letters to this side go, as `web/src/talk/main.ts` has it.
fn path(to: Side) -> String {
    format!("/letters/{}", to.name())
}

/// The server, which has no state.
#[derive(Debug, Clone, Copy)]
pub struct Relay;

impl World for Relay {
    type Page = Paged<Letters>;
    type Hears = Source<Vec<Given>>;
    type Who = Who;
    type Act = Write;
    type Event = Never;

    fn flags(&self, who: Who, held: &Device, _: i64, nth: usize) -> String {
        let run = format!("{nth:064x}");
        let keys = keys().map(|key| key.as_str().to_owned());
        json!({ "who": who.side(), "run": run, "keys": keys, "device": held }).to_string()
    }

    fn acts(&self, _: Who, Write(words): &Write) -> Vec<Deed<Msg<Letters>, Never>> {
        vec![
            Deed::Tells(Msg::Act(Act::Typed((*words).to_owned()))),
            Deed::Tells(Msg::Act(Act::Send)),
        ]
    }

    fn device(&self, who: Who) -> Who {
        match who {
            Who::Ada | Who::AdaToo => Who::Ada,
            Who::Bo => Who::Bo,
        }
    }

    fn signs(&self, who: Who, unsigned: &Unsigned) -> Thing {
        signed(who.side(), unsigned)
    }

    fn mail(&self, who: Who, holder: &str, (): &()) -> Mail<String> {
        let other = whose(&Holder::Other(holder.to_owned()), &keys())
            .expect("the holder is one of the two");
        Mail {
            to: path(other),
            from: path(who.side()),
            after: String::new(),
        }
    }

    fn serve(
        &mut self,
        _: Who,
        _: i64,
        request: Request<Never, Never, String>,
    ) -> Served<Who, String> {
        match request {
            Request::Letter { to, words } => Served {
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
                            words: words.clone(),
                        },
                    })
                    .collect(),
            },
            Request::Post { body: never, .. } | Request::Own(never) => match never {},
        }
    }

    fn happens(&mut self, _: i64, event: Never) -> Vec<Pushed<Who, String>> {
        match event {}
    }
}

/// That a message was said, by the name of its object.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Said {
    at: i64,
    name: String,
    by: Side,
    words: String,
}

fn known(model: &Live<State>) -> &Known<State> {
    model.known().expect("the page opened")
}

impl Reads for Relay {
    type Fact = Said;
    type Reading = Vec<Message>;

    fn facts(&self, model: &Live<State>) -> BTreeSet<Said> {
        let said = known(model).said.value.iter();
        said.map(|((at, name), said)| Said {
            at: *at,
            name: name.to_hex(),
            by: said.by,
            words: said.words.clone(),
        })
        .collect()
    }

    fn reads(&self, model: &Live<State>) -> Vec<Message> {
        let known = known(model);
        let said = known.said.value.iter();
        said.map(|(key, said)| row(key, said, &known.with.value))
            .collect()
    }

    fn meaning(&self, who: Who, facts: &BTreeSet<Said>, _: &[Thing]) -> Vec<Message> {
        let message = |said: &Said| Message {
            by: if said.by == who.side() {
                By::Me(Reached::Saved)
            } else {
                By::Other(said.by.name().to_owned())
            },
            at: Moment(said.at),
            words: said.words.clone(),
        };
        facts.iter().map(message).collect()
    }
}
