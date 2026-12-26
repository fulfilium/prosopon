use prodrome_json::{At as Place, FromJson, Obj, Refused};
use serde::Serialize;
use ts_rs::TS;
use viewtree::asks::Handle;
use viewtree::kit::Reading;
use viewtree::wire::{members, tagged};
use viewtree::{Answer, At, Frontier, ReadAt, Text, Whose};

use crate::behind::Behind;
use crate::input::Input;
use crate::slot::Slot;

/// An input whose answer the host hands over beside it as JSON text (`Hosted::reply`): a held
/// reading's, or a one-time ask's.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(tag = "type")]
pub enum Reply<H, A> {
    Held {
        ask: H,
        behind: Option<Behind>,
        /// The state the reading was read at, as [`Input::Held`].
        at: Option<At>,
        /// Who made what changed, as [`Input::Held`].
        whose: Whose,
    },
    Answered {
        ask: A,
    },
}

impl<H: FromJson, A: FromJson> FromJson for Reply<H, A> {
    fn read(at: Place<'_>) -> Result<Self, Refused> {
        let (object, tag) = tagged(at)?;
        match tag {
            "Held" => {
                let [ask, behind, state, whose] =
                    members(object, &["ask", "behind", "at", "whose"])?;
                Ok(Reply::Held {
                    ask: object.get(ask, "ask")?,
                    behind: object.get(behind, "behind")?,
                    at: object.get(state, "at")?,
                    whose: object.get(whose, "whose")?,
                })
            }
            "Answered" => {
                let [ask] = members(object, &["ask"])?;
                Ok(Reply::Answered {
                    ask: object.get(ask, "ask")?,
                })
            }
            other => Err(Obj::unknown_tag("type", other, &["Held", "Answered"])),
        }
    }
}

impl Reply<Handle, Handle> {
    /// The reply with the ask the host named by handle, as [`Input::resolve`].
    pub fn resolve<H, A, S>(
        self,
        ask: impl FnOnce(Handle) -> Option<Slot<H, A, S>>,
    ) -> Option<Reply<H, A>> {
        Some(match self {
            Reply::Held {
                ask: handle,
                behind,
                at,
                whose,
            } => Reply::Held {
                ask: ask(handle)?.held()?,
                behind,
                at,
                whose,
            },
            Reply::Answered { ask: handle } => Reply::Answered {
                ask: ask(handle)?.asked()?,
            },
        })
    }
}

impl<H, A> Reply<H, A> {
    /// The input it is, with `text` as its answer's body.
    #[must_use]
    pub fn with<C, S>(self, text: Vec<u8>) -> Input<C, H, A, S> {
        let answer = Answer::Done {
            body: Text::of(text),
        };
        match self {
            Reply::Held {
                ask,
                behind,
                at,
                whose,
            } => Input::Held {
                ask,
                reading: Reading::Val { v: answer },
                behind,
                at,
                whose,
            },
            Reply::Answered { ask } => Input::Answered { ask, answer },
        }
    }
}

impl<H, A> Frontier for Reply<H, A> {
    fn at(&self) -> ReadAt {
        match self {
            Reply::Held { at, whose, .. } => ReadAt::reading(at.clone(), *whose),
            Reply::Answered { .. } => ReadAt::Unsaid,
        }
    }
}
