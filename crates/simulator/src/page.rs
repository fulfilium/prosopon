//! The one module that touches a program's runtime. A page is driven as the browser host drives it: each input and each
//! reply crosses as JSON, and the effects and the changes to the listeners are taken after every step.

use std::ops::Range;

use prosopon::{Effect, Input, Name, Reply};
use serde::Serialize;
use viewtree::asks::Handle;
use viewtree::gap::Unkept;
use viewtree::host::Host;
use viewtree::kit::Reading;
use viewtree::node::On;
use viewtree::{Answer, Beside, Program, Struck, SubPatch, Text, Whose};

use crate::world::{Asking, Body, From, Listening, Listens, Local, Model, Own, Way, World};

/// One line of what happened at a place, as JSON where the browser host has it as JSON. Two runs are one run when their
/// lines are the same, and the browser agrees with the simulator when its lines are.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "type")]
pub enum Line {
    /// The page was opened with these flags.
    Opened { flags: String },
    /// The person did something; its effects follow.
    Acted,
    /// The program was told this input.
    Input { input: String },
    /// The program was told this reply, whose body lies beside it.
    Reply { reply: String, body: String },
    /// The program was told that the person wrote the thing of this name.
    Wrote { name: String },
    /// A listener started or stopped.
    Listens { change: String },
    /// The program asked for this.
    Asked { effect: String },
    /// The program had this shown or said to the person, or moved what they see, and no answer comes of it.
    Shown { effect: String },
    /// These patches were drawn.
    Drew { patches: Vec<u8> },
    /// The page was closed.
    Closed,
}

/// What a program is told by what is around it.
pub(crate) enum Told {
    Input(Input<serde_json::Value, Handle, Handle, Handle, Beside>),
    Reply(Reply<Handle, Handle>, Text),
    Wrote(Name),
    Holder(OfHolder),
    /// What a holder of the page's store said at this time.
    Stored {
        ask: Handle,
        at: i64,
        whose: Whose,
        body: Text,
    },
}

/// What a page of `viewtree::page` is told beside the inputs of `prosopon`: as its `Input` and its `Offer` read it.
#[derive(Serialize)]
#[serde(tag = "type")]
pub(crate) enum OfHolder {
    Unreached { ask: Handle },
    Refused { ask: Handle, words: String },
    Unkept { ask: Handle, why: Unkept },
    Online { ask: Handle },
    Undo { ask: Handle },
    Waited { ask: Handle },
}

/// As the `Reply` of `viewtree::page` reads it.
#[derive(Serialize)]
#[serde(tag = "type")]
enum Reads {
    Stored { ask: Handle, at: i64, whose: Whose },
}

impl Told {
    /// The answer to an ask that is made once. A body goes beside the input, as in the browser (`deliver.ts`).
    pub(crate) fn answered(ask: Handle, answer: Answer) -> Self {
        match aside(answer) {
            Ok(body) => Told::Reply(Reply::Answered { ask }, body),
            Err(answer) => Told::Input(Input::Answered { ask, answer }),
        }
    }

    /// What a held path or a local reads now.
    pub(crate) fn held(ask: Handle, answer: Answer) -> Self {
        let whose = Whose::Outside;
        match aside(answer) {
            Ok(body) => Told::Reply(
                Reply::Held {
                    ask,
                    behind: None,
                    at: None,
                    whose,
                },
                body,
            ),
            Err(v) => Told::Input(Input::Held {
                ask,
                reading: Reading::Val { v },
                behind: None,
                at: None,
                whose,
            }),
        }
    }
}

fn aside(answer: Answer) -> Result<Text, Answer<Beside>> {
    match answer {
        Answer::Done { body } => Ok(body),
        Answer::Refused { status, words } => Err(Answer::Refused { status, words }),
        Answer::Unreached => Err(Answer::Unreached),
    }
}

pub(crate) type Source<W> = Listens<Local<W>, From<W>, Way<W>>;
pub(crate) type Asked<W> = Effect<Handle, Body<W>, Own<W>>;

/// What a step of a program asks of the interpreter: the changes to the listeners, to be made first, and the effects.
pub(crate) struct Step<W: World> {
    pub(crate) listens: Vec<SubPatch<Handle, Source<W>>>,
    pub(crate) effects: Vec<Asked<W>>,
}

/// An open page.
pub(crate) struct Page<W: World>(Host<W::Page>);

/// `value` as it crosses to the program and back.
pub(crate) fn printed(value: &impl Serialize) -> String {
    serde_json::to_string(value).expect("what crosses to a program prints as JSON")
}

type Patches = Result<Option<Vec<u8>>, String>;

impl<W: World> Page<W> {
    pub(crate) fn open(flags: String, log: &mut Vec<Line>) -> (Self, Step<W>) {
        let (host, patches) =
            Host::start(&flags).unwrap_or_else(|refused| panic!("{refused}, in {flags}"));
        log.push(Line::Opened { flags });
        let mut page = Self(host);
        let step = page.step(Some(patches), log);
        (page, step)
    }

    /// The page as the program stands on it.
    pub(crate) fn host(&self) -> &Host<W::Page> {
        &self.0
    }

    /// Reports the rows in view as the browser does: the ids of their elements, and the first of them as the one kept in
    /// its place, unless the page stands at its start.
    pub(crate) fn look(&mut self, rows: &Range<usize>, log: &mut Vec<Line>) -> Step<W> {
        let drawn = self.0.rows();
        let end = rows.end.min(drawn.len());
        let start = rows.start.min(end);
        let ids: Vec<u32> = drawn[start..end].iter().map(|row| row.0).collect();
        let anchor = ids.first().copied().filter(|_| start > 0);
        let patches = self.0.look(anchor, &ids);
        self.step(patches, log)
    }

    /// The press on what tells the person of what is new.
    pub(crate) fn apply(&mut self, log: &mut Vec<Line>) -> Step<W> {
        log.push(Line::Acted);
        let patches = self.0.show();
        self.step(patches, log)
    }

    pub(crate) fn act(&mut self, msg: <W::Page as Program>::Msg, log: &mut Vec<Line>) -> Step<W> {
        log.push(Line::Acted);
        let patches = self.0.sent(msg);
        self.step(Some(patches), log)
    }

    /// What the drawn page makes of a key: the first listener of the page that has an act for it, as the browser asks them
    /// while nothing has focus.
    pub(crate) fn pressed(&self, struck: Struck) -> Option<<W::Page as Program>::Msg> {
        let mut told = None;
        W::Page::view(self.0.seen()).elements(&mut |_, e| {
            if told.is_none() {
                let mut hears = e.on.iter().filter(|l| l.on() == On::Stroke);
                told = hears.find_map(|l| l.answer(struck.print()));
            }
        });
        told
    }

    pub(crate) fn tell(&mut self, told: Told, log: &mut Vec<Line>) -> Step<W> {
        let patches = match told {
            Told::Input(input) => self.input(printed(&input), log),
            Told::Holder(input) => self.input(printed(&input), log),
            Told::Reply(reply, body) => self.reply(printed(&reply), body.bytes(), log),
            Told::Stored {
                ask,
                at,
                whose,
                body,
            } => {
                let reply = Reads::Stored { ask, at, whose };
                self.reply(printed(&reply), body.bytes(), log)
            }
            Told::Wrote(name) => {
                let name = name.to_hex();
                log.push(Line::Wrote { name: name.clone() });
                Ok(self.0.wrote(name))
            }
        };
        let patches = patches.unwrap_or_else(|refused| panic!("the program cannot read {refused}"));
        self.step(patches, log)
    }

    fn input(&mut self, input: String, log: &mut Vec<Line>) -> Patches {
        let patches = self.0.input(&input);
        log.push(Line::Input { input });
        patches
    }

    fn reply(&mut self, reply: String, body: &[u8], log: &mut Vec<Line>) -> Patches {
        let patches = self.0.reply(&reply, body.to_vec());
        let body = String::from_utf8_lossy(body).into_owned();
        log.push(Line::Reply { reply, body });
        patches
    }

    pub(crate) fn model(&self) -> &Model<W> {
        self.0.model()
    }

    fn step(&mut self, patches: Option<Vec<u8>>, log: &mut Vec<Line>) -> Step<W> {
        drew(patches, log);
        let listens = self.0.listeners();
        for change in &listens {
            let change = printed(change);
            log.push(Line::Listens { change });
        }
        Step {
            listens: listens
                .into_iter()
                .map(|change| match change {
                    SubPatch::Start { slot, source } => SubPatch::Start {
                        slot,
                        source: W::Hears::from(source).source(),
                    },
                    SubPatch::Stop { slot } => SubPatch::Stop { slot },
                })
                .collect(),
            effects: self.0.told().into_iter().map(Asking::effect).collect(),
        }
    }
}

fn drew(patches: Option<Vec<u8>>, log: &mut Vec<Line>) {
    log.extend(
        patches
            .filter(|patches| !patches.is_empty())
            .map(|patches| Line::Drew { patches }),
    );
}
