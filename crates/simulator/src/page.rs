//! The one module that touches a program's runtime. A page is driven as the browser host drives it: each input and each
//! reply crosses as JSON, and the effects and the changes to the listeners are taken after every step.

use prosopon::{Effect, Input, Name, Never, Reply, Sub};
use serde::Serialize;
use viewtree::asks::Handle;
use viewtree::host::Host;
use viewtree::kit::Reading;
use viewtree::{Answer, Beside, SubPatch, Text, Whose};

use crate::world::{Asking, Body, From, Key, Listening, Local, Model, Own, World};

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
    Input(Input<Never, Handle, Handle, Handle, Beside>),
    Reply(Reply<Handle, Handle>, Text),
    Wrote(Name),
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

pub(crate) type Source<W> = Sub<Local<W>, Key<W>, From<W>>;
pub(crate) type Asked<W> = Effect<Handle, Body<W>, Own<W>>;

/// What a step of a program asks of the interpreter: the changes to the listeners, to be made first, and the effects.
pub(crate) struct Step<W: World> {
    pub(crate) listens: Vec<SubPatch<Handle, Source<W>>>,
    pub(crate) effects: Vec<Asked<W>>,
}

/// A value whose JSON is a text, as that text: a thing's name, or a key.
pub(crate) fn spelled(value: &impl Serialize) -> String {
    match serde_json::to_value(value) {
        Ok(serde_json::Value::String(text)) => text,
        other => panic!("{other:?} is no text"),
    }
}

/// An open page.
pub(crate) struct Page<W: World>(Host<W::Page>);

/// `value` as it crosses to the program and back.
pub(crate) fn printed(value: &impl Serialize) -> String {
    serde_json::to_string(value).expect("what crosses to a program prints as JSON")
}

impl<W: World> Page<W> {
    pub(crate) fn open(flags: String, log: &mut Vec<Line>) -> (Self, Step<W>) {
        let (host, patches) =
            Host::start(&flags).unwrap_or_else(|refused| panic!("{refused}, in {flags}"));
        log.push(Line::Opened { flags });
        let mut page = Self(host);
        let step = page.step(Some(patches), log);
        (page, step)
    }

    pub(crate) fn act(
        &mut self,
        msg: <W::Page as viewtree::Program>::Msg,
        log: &mut Vec<Line>,
    ) -> Step<W> {
        log.push(Line::Acted);
        let patches = self.0.sent(msg);
        self.step(Some(patches), log)
    }

    pub(crate) fn tell(&mut self, told: Told, log: &mut Vec<Line>) -> Step<W> {
        let patches = match told {
            Told::Input(input) => {
                let input = printed(&input);
                let patches = self.0.input(&input);
                log.push(Line::Input { input });
                patches
            }
            Told::Reply(reply, body) => {
                let reply = printed(&reply);
                let patches = self.0.reply(&reply, body.bytes().to_vec());
                let body = String::from_utf8_lossy(body.bytes()).into_owned();
                log.push(Line::Reply { reply, body });
                patches
            }
            Told::Wrote(name) => {
                let name = spelled(&name);
                log.push(Line::Wrote { name: name.clone() });
                Ok(self.0.wrote(name))
            }
        };
        let patches = patches.unwrap_or_else(|refused| panic!("the program cannot read {refused}"));
        self.step(patches, log)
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
                        source: source.source(),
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
