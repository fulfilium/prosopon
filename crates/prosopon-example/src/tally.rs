//! The Tally page: how many tasks were added, over the store of the page of tasks. The two stand in one tab, and one
//! [`Thread`](prosopon_store::thread::Thread) holds the store for both.

use prosopon::Never;
use prosopon_store::keeper::Threaded;
use prosopon_store::proof::Session;
use prosopon_store::server::Server;
use prosopon_store::shelf::Shelf;
use prosopon_store::tells::Readings;
use viewtree::page::{Expresses, HostedPage, Writing};
use viewtree::replica::Computes;
use viewtree::state::Known;
use viewtree::{Handle, Node, Parts, node, view};

use crate::added::{Added, words};
use crate::office::ADDED;
use crate::page::{Example, Flags};
use crate::tasks::Tasks;

/// The reading of the tasks, which the page of tasks asks the thread for.
pub(crate) const TASKS: &str = "tasks";

/// What the thread of the two pages holds.
impl Threaded for Example {
    type Recorded = Tasks;
    type Proves = Session;
    type Flags = Flags;
    fn readings() -> Readings<Tasks, Session> {
        Readings::default()
            .reading::<Added>(ADDED)
            .reading::<Tasks>(TASKS)
    }
}

#[derive(Parts)]
#[store(Shelf<Tasks, Session, Server>)]
#[expect(dead_code, reason = "it names the parts and is never a value")]
pub struct State {
    #[place(shared = "tasks")]
    added: Added,
}

type Effect = prosopon::Effect<Never, Never, Never>;

pub struct Tally;

impl Expresses for Tally {
    type State = State;
    type Act = Never;
    type Effect = Effect;
    type Flags = Flags;

    fn page() -> Writing<State, Never, Effect, Flags> {
        Writing {
            init: |_| (Vec::new(), Vec::new()),
            act: |_, never| match never {},
            view,
            replica: |flags| StateReplica {
                store: flags.store(),
                added: Computes::server(ADDED),
            },
            now: |_| 0,
        }
    }
}

fn view(known: &Known<State>) -> Node<Never> {
    view! { P "tally" [words(&known.added)] }
}

impl HostedPage for Tally {
    type Told = prosopon::Effect<Handle, Never, Never>;
    fn told(effect: Effect, ask: impl FnMut(Never) -> Handle) -> Self::Told {
        effect.map(ask)
    }

    type Input = node::Never;
    fn input(never: Self::Input, _: impl FnOnce(Handle) -> Option<Never>) -> Option<Never> {
        match never {}
    }

    type Reply = node::Never;
    fn reply(
        never: Self::Reply,
        _: Vec<u8>,
        _: impl FnOnce(Handle) -> Option<Never>,
    ) -> Option<Never> {
        match never {}
    }
}
