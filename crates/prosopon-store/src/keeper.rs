//! A [`Thread`] as a program with no view, so that the host of a page runs it in a worker (`web/src/prosopon/thread.ts`).

use std::marker::PhantomData;

use prodrome_json::FromJson;
use prosopon::letters::{Answered, Asked, LetGo, Letter};
use viewtree::asks::Handle;
use viewtree::host::Hosted;
use viewtree::live::{Heard, Slot, Spoken, Telling};
use viewtree::page::{Input, Reply};
use viewtree::{Answer, Node, Program, Subs, node};

use crate::proof::Proves;
use crate::server::{Gives, Says, Server, Stored};
use crate::shelf::{Recorded, Shelf};
use crate::tells::{Readings, Sent};
use crate::thread::{Thread, closed};

/// What the thread of an application holds.
pub trait Threaded: 'static {
    type Recorded: Recorded + 'static;
    type Proves: Proves;
    /// How its host opens the store.
    type Flags: FromJson + Into<Shelf<Self::Recorded, Self::Proves, Server>>;
    /// The values that its pages can ask for.
    fn readings() -> Readings<Self::Recorded, Self::Proves>;
}

/// The program of a thread that holds what `K` says.
pub struct Keeper<K>(PhantomData<fn() -> K>);

#[derive(Clone)]
pub enum Msg {
    Heard(Spoken<Says>),
    /// A page posted a letter, or a body that is none.
    Asked(Letter, Result<Sent, String>),
    LetGo(Letter),
}

impl<K: Threaded> Program for Keeper<K> {
    type Model = Thread<K::Recorded, K::Proves>;
    type Msg = Msg;
    type Effect = Answered<Stored>;
    type Flags = K::Flags;
    type Slot = Slot;
    type Sub = Telling<Gives>;

    fn init(flags: K::Flags) -> (Self::Model, Vec<Self::Effect>) {
        (Thread::new(flags.into(), K::readings()), Vec::new())
    }

    fn update(thread: &mut Self::Model, msg: Msg) -> Vec<Self::Effect> {
        match msg {
            Msg::Heard(spoken) => thread.heard(spoken),
            Msg::Asked(letter, Ok(sent)) => thread.asked(letter, sent),
            Msg::Asked(letter, Err(words)) => {
                let answer = closed(words);
                return vec![Answered { letter, answer }];
            }
            Msg::LetGo(letter) => thread.let_go(letter),
        }
        thread.answers()
    }

    fn view(_: &Self::Model) -> Node<Msg> {
        node::text("")
    }

    fn subscriptions(thread: &Self::Model) -> Subs<Slot, Telling<Gives>> {
        thread.lines()
    }
}

impl<K: Threaded> Hosted for Keeper<K> {
    type Told = Answered;
    fn told(
        Answered { letter, answer }: Answered<Stored>,
        _: impl FnMut(Slot) -> Handle,
    ) -> Answered {
        let answer = match answer {
            Answer::Done { body } => match serde_json::to_string(&body) {
                Ok(body) => Answer::Done { body },
                Err(error) => closed(error.to_string()),
            },
            Answer::Refused { status, words } => Answer::Refused { status, words },
            Answer::Unreached => Answer::Unreached,
        };
        Answered { letter, answer }
    }

    type Input = Input<LetGo>;
    fn input(input: Input<LetGo>, ask: impl FnOnce(Handle) -> Option<Slot>) -> Option<Msg> {
        match input.heard() {
            Ok((handle, heard)) => ask(handle)?.hears(heard).map(Msg::Heard),
            Err(LetGo::LetGo { letter }) => Some(Msg::LetGo(letter)),
        }
    }

    type Reply = Reply<Asked>;
    fn reply(
        reply: Reply<Asked>,
        text: Vec<u8>,
        ask: impl FnOnce(Handle) -> Option<Slot>,
    ) -> Option<Msg> {
        match reply.stored() {
            Ok((handle, _)) => ask(handle)?.hears(Heard::read(&text)).map(Msg::Heard),
            Err(Asked::Asked { letter }) => Some(Msg::Asked(letter, Sent::read(&text))),
        }
    }
}
