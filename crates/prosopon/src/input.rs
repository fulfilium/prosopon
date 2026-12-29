use prodrome_json::{At as Place, Claimed, FromJson, FromMembers, Obj, Refused, View};
use serde::Serialize;
use ts_rs::TS;
use viewtree::asks::Handle;
use viewtree::kit::Reading;
use viewtree::wire::{members, tagged};
use viewtree::{Answer, Beside, Source, Text, Whose};

use crate::behind::Behind;
use crate::kept::{Keeping, Name, Thing};
use crate::never::Never;
use crate::slot::Slot;
use viewtree::{At, Frontier, ReadAt};

/// What the host tells a page: its context `C`, a move of its address, a held reading, an answer, or a stream's frame.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(tag = "type")]
#[ts(concrete(B = Text))]
pub enum Input<C, H, A, S = Never, B = Text> {
    /// What the person's device says of this page, such as the viewport or the colour scheme. It is no news from
    /// anybody else, so the page shows it at once, as it does a step of theirs.
    Context(C),
    /// The address of the page moved to the fragment `hash`, `#` included and empty where there is none: the person
    /// pressed a link, went back or typed, or the program asked for it with an effect such as `Effect::Go`. It is the
    /// person's in each case, so a program asks for a move only in answer to a step of theirs.
    Moved {
        hash: String,
    },
    Held {
        ask: H,
        reading: Reading<Answer<B>>,
        behind: Option<Behind>,
        /// The state the reading was read at; none means it includes nothing the person wrote on this page.
        at: Option<At>,
        /// Who made what changed since the last message of this ask: `Person` only if the person alone did, here or on
        /// another device. The page shows that at once; anybody else's change waits as any reading does.
        whose: Whose,
    },
    Answered {
        ask: A,
        answer: Answer<B>,
    },
    /// What came of an `Effect::Keep` or an `Effect::Forget`.
    Kept {
        ask: A,
        keeping: Keeping,
    },
    /// What this device holds changed, by this page or another: it now holds `things` too, and no longer what `gone`
    /// calls. It is the person's if any of the things that came or went was kept as theirs, so the page shows it at
    /// once; else it waits as any reading does.
    Changed {
        ask: S,
        whose: Whose,
        things: Vec<Thing>,
        gone: Vec<Name>,
    },
    Heard {
        ask: S,
        frame: String,
        /// The last id the stream's server has given; empty when it gave none, and for a key.
        id: String,
        /// The state the frame was served at; none means it includes nothing of the person's.
        at: Option<At>,
        /// Who made it: `Person` for a key they pressed or a source the program knows they drove, so that the page shows
        /// what it changes at once; `Outside` for a stream's frame.
        whose: Whose,
    },
    Opened {
        ask: S,
    },
    /// The stream gave up after its tries, until the network may be back.
    Lost {
        ask: S,
    },
}

impl<C: FromMembers, H: FromJson, A: FromJson, S: FromJson, B: FromJson> FromJson
    for Input<C, H, A, S, B>
{
    fn read(at: Place<'_>) -> Result<Self, Refused> {
        let (object, tag) = tagged(at)?;
        match tag {
            "Context" => {
                let claimed = Claimed::Also(&["type"], &Claimed::Empty);
                C::read_in(object, View::Whole(claimed)).map(Input::Context)
            }
            "Moved" => {
                let [hash] = members(object, &["hash"])?;
                Ok(Input::Moved {
                    hash: object.get(hash, "hash")?,
                })
            }
            "Held" => {
                let [ask, reading, behind, at, whose] =
                    members(object, &["ask", "reading", "behind", "at", "whose"])?;
                Ok(Input::Held {
                    ask: object.get(ask, "ask")?,
                    reading: object.get(reading, "reading")?,
                    behind: object.get(behind, "behind")?,
                    at: object.get(at, "at")?,
                    whose: object.get(whose, "whose")?,
                })
            }
            "Answered" => {
                let [ask, answer] = members(object, &["ask", "answer"])?;
                Ok(Input::Answered {
                    ask: object.get(ask, "ask")?,
                    answer: object.get(answer, "answer")?,
                })
            }
            "Kept" => {
                let [ask, keeping] = members(object, &["ask", "keeping"])?;
                Ok(Input::Kept {
                    ask: object.get(ask, "ask")?,
                    keeping: object.get(keeping, "keeping")?,
                })
            }
            "Changed" => {
                let [ask, whose, things, gone] =
                    members(object, &["ask", "whose", "things", "gone"])?;
                Ok(Input::Changed {
                    ask: object.get(ask, "ask")?,
                    whose: object.get(whose, "whose")?,
                    things: object.get(things, "things")?,
                    gone: object.get(gone, "gone")?,
                })
            }
            "Heard" => {
                let [ask, frame, id, at, whose] =
                    members(object, &["ask", "frame", "id", "at", "whose"])?;
                Ok(Input::Heard {
                    ask: object.get(ask, "ask")?,
                    frame: object.get(frame, "frame")?,
                    id: object.get(id, "id")?,
                    at: object.get(at, "at")?,
                    whose: object.get(whose, "whose")?,
                })
            }
            "Opened" => {
                let [ask] = members(object, &["ask"])?;
                Ok(Input::Opened {
                    ask: object.get(ask, "ask")?,
                })
            }
            "Lost" => {
                let [ask] = members(object, &["ask"])?;
                Ok(Input::Lost {
                    ask: object.get(ask, "ask")?,
                })
            }
            other => Err(Obj::unknown_tag(
                "type",
                other,
                &[
                    "Context", "Moved", "Held", "Answered", "Kept", "Changed", "Heard", "Opened",
                    "Lost",
                ],
            )),
        }
    }
}

impl<C, H: Clone, A, S, B> Input<C, H, A, S, B> {
    /// The source this input is a whole reading of: the context, or a held ask. The other inputs
    /// are changes, which a page's [`Program::holds`](viewtree::Program::holds) leaves as none.
    pub fn reading_of(&self) -> Option<Source<Slot<H, A, S>>> {
        match self {
            Input::Context(_) => Some(Source::Context),
            Input::Held { ask, .. } => Some(Source::Slot(Slot::Held(ask.clone()))),
            Input::Moved { .. }
            | Input::Answered { .. }
            | Input::Kept { .. }
            | Input::Changed { .. }
            | Input::Heard { .. }
            | Input::Opened { .. }
            | Input::Lost { .. } => None,
        }
    }
}

impl<C, B> Input<C, Handle, Handle, Handle, B> {
    /// The input with the asks the host named by handle: none if `ask` knows no ask of the case
    /// that its handle names.
    pub fn resolve<H, A, S>(
        self,
        ask: impl FnOnce(Handle) -> Option<Slot<H, A, S>>,
    ) -> Option<Input<C, H, A, S, B>> {
        Some(match self {
            Input::Context(context) => Input::Context(context),
            Input::Moved { hash } => Input::Moved { hash },
            Input::Held {
                ask: handle,
                reading,
                behind,
                at,
                whose,
            } => Input::Held {
                ask: ask(handle)?.held()?,
                reading,
                behind,
                at,
                whose,
            },
            Input::Answered {
                ask: handle,
                answer,
            } => Input::Answered {
                ask: ask(handle)?.asked()?,
                answer,
            },
            Input::Kept {
                ask: handle,
                keeping,
            } => Input::Kept {
                ask: ask(handle)?.asked()?,
                keeping,
            },
            Input::Changed {
                ask: handle,
                whose,
                things,
                gone,
            } => Input::Changed {
                ask: ask(handle)?.streamed()?,
                whose,
                things,
                gone,
            },
            Input::Heard {
                ask: handle,
                frame,
                id,
                at,
                whose,
            } => Input::Heard {
                ask: ask(handle)?.streamed()?,
                frame,
                id,
                at,
                whose,
            },
            Input::Opened { ask: handle } => Input::Opened {
                ask: ask(handle)?.streamed()?,
            },
            Input::Lost { ask: handle } => Input::Lost {
                ask: ask(handle)?.streamed()?,
            },
        })
    }
}

impl<C, H, A, S> Input<C, H, A, S, Beside> {
    /// The input as a page reads it; it carries no answer's body.
    #[must_use]
    pub fn bare(self) -> Input<C, H, A, S> {
        fn refused(a: Answer<Beside>) -> Answer {
            match a {
                Answer::Done { body } => match body {},
                Answer::Refused { status, words } => Answer::Refused { status, words },
                Answer::Unreached => Answer::Unreached,
            }
        }
        match self {
            Input::Context(c) => Input::Context(c),
            Input::Moved { hash } => Input::Moved { hash },
            Input::Held {
                ask,
                reading,
                behind,
                at,
                whose,
            } => Input::Held {
                ask,
                reading: reading.map(refused),
                behind,
                at,
                whose,
            },
            Input::Answered { ask, answer } => Input::Answered {
                ask,
                answer: refused(answer),
            },
            Input::Kept { ask, keeping } => Input::Kept { ask, keeping },
            Input::Changed {
                ask,
                whose,
                things,
                gone,
            } => Input::Changed {
                ask,
                whose,
                things,
                gone,
            },
            Input::Heard {
                ask,
                frame,
                id,
                at,
                whose,
            } => Input::Heard {
                ask,
                frame,
                id,
                at,
                whose,
            },
            Input::Opened { ask } => Input::Opened { ask },
            Input::Lost { ask } => Input::Lost { ask },
        }
    }
}

impl<C, H, A, S, B> Frontier for Input<C, H, A, S, B> {
    fn at(&self) -> ReadAt {
        match self {
            Input::Held {
                reading: Reading::Loading,
                ..
            } => ReadAt::Unread,
            Input::Held { at, whose, .. } | Input::Heard { at, whose, .. } => {
                ReadAt::reading(at.clone(), *whose)
            }
            Input::Answered { .. }
            | Input::Kept { .. }
            | Input::Opened { .. }
            | Input::Lost { .. } => ReadAt::Unsaid,
            // A move of the address is the person's, and the device and its screen are theirs.
            Input::Context(_)
            | Input::Moved { .. }
            | Input::Changed {
                whose: Whose::Person,
                ..
            } => ReadAt::Own,
            Input::Changed {
                whose: Whose::Outside,
                ..
            } => ReadAt::News,
        }
    }
}
