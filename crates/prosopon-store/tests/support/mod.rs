//! Two ways to prove the writes of a store, and a browser with a device that keeps what its tabs give it.

use std::collections::{BTreeMap, BTreeSet};

use prodrome::composed::{self, Composed};
use prodrome::event::{Actor, Hash};
use prodrome::reference::Todo;
use prodrome::schema::Schema;
use prodrome::sign::{PublicKey, Secret};
use prosopon::{Device, Given, Line, Thing, Unsigned};
use prosopon_store::objects::History;
use prosopon_store::office::Office;
use prosopon_store::proof::{Keys, Proves, Session, Signed, Writer, signed};
use prosopon_store::run::Run;
use prosopon_store::server::{Gives, Says, Server, Stored, opening_named};
use prosopon_store::shelf::{Recorded, Shelf};
use prosopon_store::thread::Thread;
use viewtree::live::{Heard, Live, Msg, Slot, Source, Spoken, Syncing};
use viewtree::replica::Store;
use viewtree::state::{Holder, Shared};

pub type Kind = Composed<Todo>;

const STORE: &str = "example.test";

/// A device of Ada's.
#[derive(Clone, Copy)]
pub enum Of {
    /// The one with the pages and the thread.
    Here,
    Elsewhere,
}

/// Who proves the writes of a world.
pub trait Setting: Proves {
    /// The events that a fold counts, each with its name. A write comes after those that it rests on.
    fn events<'a>(history: &History<'a, Kind, Self>) -> Result<Vec<(Hash, &'a Kind)>, String>;
    fn writer(run: u8, of: Of) -> Writer<Self::Key>;
    fn office<R: Recorded<Kind = Kind>>(run: u8) -> Office<R, Self>;
    fn sender() -> Self::Sender;
    /// What the device gives back for `unsigned`.
    fn signature_by(of: Of, unsigned: &Unsigned) -> Thing;
}

impl Setting for Session {
    fn events<'a>(history: &History<'a, Kind, Self>) -> Result<Vec<(Hash, &'a Kind)>, String> {
        let dag = history.dag();
        let names = dag.linearise().map_err(|e| e.to_string())?;
        let event = |name: &Hash| Some((*name, dag.get(name)?.event()?));
        Ok(names.iter().filter_map(event).collect())
    }
    fn writer(run: u8, _: Of) -> Writer<()> {
        Writer::session(Run::from([run; 32]), "ada", 0).expect("an actor")
    }
    fn office<R: Recorded<Kind = Kind>>(run: u8) -> Office<R> {
        Office::open(&vocabulary(), Self::writer(run, Of::Here), STORE, []).expect("opens")
    }
    fn sender() -> Actor {
        ada()
    }
    fn signature_by(_: Of, unsigned: &Unsigned) -> Thing {
        panic!("nobody signs {unsigned:?}")
    }
}

/// The office has the root key.
pub fn root() -> Secret {
    Secret::new(&"a".repeat(64)).expect("a seed")
}

pub fn secret(of: Of) -> Secret {
    let seed = match of {
        Of::Here => "b",
        Of::Elsewhere => "c",
    };
    Secret::new(&seed.repeat(64)).expect("a seed")
}

/// Each reads what its own key says and what the office says.
fn keys(key: PublicKey) -> Keys {
    Keys {
        root: key.clone(),
        key,
        roots: [root().public()].into(),
    }
}

impl Setting for Signed {
    fn events<'a>(history: &History<'a, Kind, Self>) -> Result<Vec<(Hash, &'a Kind)>, String> {
        let by = |root| history.by(root).map_err(|e| e.to_string());
        let proven = history.roots().map(by).collect::<Result<Vec<_>, _>>()?;
        let events: BTreeMap<_, _> = proven
            .into_iter()
            .flatten()
            .map(|write| (write.name, write.event))
            .collect();
        let names = history.dag().linearise().map_err(|e| e.to_string())?;
        let event = |name: &Hash| Some((*name, *events.get(name)?));
        Ok(names.iter().filter_map(event).collect())
    }
    fn writer(run: u8, of: Of) -> Writer<Keys> {
        Writer {
            run: Run::from([run; 32]),
            actor: ada(),
            key: keys(secret(of).public()),
            epoch: 0,
        }
    }
    fn office<R: Recorded<Kind = Kind>>(run: u8) -> Office<R, Self> {
        let writer = Writer {
            run: Run::from([run; 32]),
            actor: Actor::new("office").expect("an actor"),
            key: Keys {
                key: root(),
                root: root().public(),
                roots: BTreeSet::new(),
            },
            epoch: 0,
        };
        let mut office = Office::open(&vocabulary(), writer, STORE, []).expect("opens");
        for of in [Of::Here, Of::Elsewhere] {
            office.admit(&ada(), &secret(of).public());
        }
        office
    }
    fn sender() {}
    fn signature_by(of: Of, unsigned: &Unsigned) -> Thing {
        signed(unsigned, &secret(of)).expect("a store asks for it")
    }
}

pub fn vocabulary() -> <Kind as Schema>::Vocabulary {
    composed::vocabulary::<Todo>().expect("admits")
}

pub fn ada() -> Actor {
    Actor::new("ada").expect("an actor")
}

pub fn begins<R: Recorded<Kind = Kind>>() -> Stored {
    opening_named::<R>(STORE).expect("begins")
}

pub fn shelf<R: Recorded<Kind = Kind>, P: Setting>(
    run: u8,
    of: Of,
    device: &Device,
) -> Shelf<R, P, Server> {
    Shelf::open(&vocabulary(), P::writer(run, of), &begins::<R>(), device).expect("opens")
}

/// What runs in the browser over a store of its own.
pub trait Tab {
    /// What it has for `holder` now.
    fn says(&self, holder: &Holder) -> Option<Syncing<Gives>>;
    fn hears(&mut self, spoken: Spoken<Says>);
}

impl<R: Recorded + 'static, P: Proves + 'static> Tab for Thread<R, P> {
    fn says(&self, holder: &Holder) -> Option<Syncing<Gives>> {
        let lines = self.lines();
        let line = lines.get(&Slot::Store(holder.clone()));
        line.map(|telling| telling.syncing.clone())
    }
    fn hears(&mut self, spoken: Spoken<Says>) {
        self.heard(spoken);
    }
}

impl<S: Shared<Store: Store<Letter = Gives, Answer = Says>>> Tab for Live<S> {
    fn says(&self, holder: &Holder) -> Option<Syncing<Gives>> {
        self.sources().iter().find_map(|(_, source)| match source {
            Source::Store(telling) if telling.holder == *holder => Some(telling.syncing.clone()),
            Source::Store(_) | Source::Undo(_) | Source::Waits(_) => None,
        })
    }
    fn hears(&mut self, spoken: Spoken<Says>) {
        self.step(Msg::Heard(spoken));
    }
}

fn given(tab: &dyn Tab) -> Vec<Given> {
    match tab.says(&Holder::Device) {
        Some(Syncing::Send {
            letter: Gives::Device(given),
            ..
        }) => given,
        Some(_) | None => Vec::new(),
    }
}

/// What the device says once it signed what `tab` gives it to sign, if that is anything.
pub fn signature<P: Setting>(of: Of, tab: &dyn Tab) -> Option<Spoken<Says>> {
    let given = given(tab);
    let things = given.iter().filter_map(|given| match given {
        Given::Unsigned(unsigned) => Some(P::signature_by(of, unsigned)),
        Given::Root(_) | Given::Replace { .. } => None,
    });
    let things: Vec<Thing> = things.collect();
    (!things.is_empty()).then_some(device(Line::Signed { things }))
}

fn device(line: Line) -> Spoken<Says> {
    Spoken::Device(Heard::Took(Says::Device(line)))
}

fn keeps(tab: &dyn Tab) -> Vec<Thing> {
    let given = given(tab);
    let things = given.iter().filter_map(|given| match given {
        Given::Root(root) => Some(root.thing.clone()),
        Given::Unsigned(_) | Given::Replace { .. } => None,
    });
    things.collect()
}

/// The device keeps what the tabs give it, and tells the others, until none gives it more.
pub fn keep_all(held: &mut Device, tabs: &mut [&mut dyn Tab]) {
    while let Device::Lasting { things: kept } = held {
        let given: Vec<Vec<Thing>> = tabs.iter().map(|tab| keeps(*tab)).collect();
        if given.iter().all(Vec::is_empty) {
            return;
        }
        for (from, things) in given.into_iter().enumerate() {
            if things.is_empty() {
                continue;
            }
            let new = things.iter().filter(|thing| !kept.contains(thing)).cloned();
            let new: Vec<Thing> = new.collect();
            kept.extend(new);
            for (at, tab) in tabs.iter_mut().enumerate() {
                let things = things.clone();
                tab.hears(device(if at == from {
                    Line::Took { things }
                } else {
                    Line::Heard { things }
                }));
            }
        }
    }
}
