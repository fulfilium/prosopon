use std::collections::{BTreeMap, BTreeSet};

use prosopon::{Device, Input, Keeping, Name, Root, Thing};
use viewtree::Whose;
use viewtree::asks::Handle;
use viewtree::gap::Unkept;

use crate::page::Told;
use crate::system::Hears;

/// What one device holds, and what it answers when it is to hold more.
#[derive(Clone)]
pub(crate) struct Store {
    pub(crate) keeping: Keeping,
    database: Database,
    roots: BTreeMap<Name, BTreeSet<Name>>,
    things: BTreeMap<Name, (Whose, Thing)>,
}

/// A full device has no room to make a database, and still shows what is in one it made before.
#[derive(Clone, Copy)]
enum Database {
    None,
    Made,
}

/// What a page may see of its device, which is settled when it opens.
pub(crate) enum Sight {
    /// It may, and the device held this at the opening.
    Sees(Known),
    /// The device had no room to make a database.
    Full,
    Barred,
}

/// The things a page knows the device to hold, each with whose it is.
pub(crate) type Known = BTreeMap<Name, Whose>;

/// What a device holds more, and less, than a page knows.
pub(crate) struct Changes {
    whose: Whose,
    things: Vec<Thing>,
    gone: Vec<Name>,
}

impl Changes {
    /// What the line to the device hears of them: it does not say what went.
    pub(crate) fn heard(self) -> Hears {
        let Self { whose, things, .. } = self;
        Hears::Came { things, whose }
    }

    pub(crate) fn told(self, ask: Handle) -> Told {
        let Self {
            whose,
            things,
            gone,
        } = self;
        Told::Input(Input::Changed {
            ask,
            whose,
            things,
            gone,
        })
    }
}

impl Store {
    pub(crate) fn new() -> Self {
        Self {
            keeping: Keeping::Kept,
            database: Database::None,
            roots: BTreeMap::new(),
            things: BTreeMap::new(),
        }
    }

    /// Holds `roots`, with what each rests on, and lets go the roots `instead`: all of it or nothing. A full device can
    /// still let go.
    pub(crate) fn keep(&mut self, roots: &[Root], instead: &[Name]) -> Keeping {
        match (self.keeping, roots, instead) {
            (_, [], []) => return Keeping::Kept,
            (Keeping::Unkept(Unkept::NoRoom), [], _) | (Keeping::Kept, ..) => {}
            (refusal @ Keeping::Unkept(_), ..) => return refusal,
        }
        for name in instead {
            self.roots.remove(name);
        }
        for Root {
            thing,
            whose,
            rests,
        } in roots
        {
            let all: Vec<&Thing> = std::iter::once(thing).chain(rests).collect();
            self.roots
                .entry(thing.name())
                .or_default()
                .extend(all.iter().map(|thing| thing.name()));
            for thing in all {
                let held = self
                    .things
                    .entry(thing.name())
                    .or_insert_with(|| (*whose, thing.clone()));
                if *whose == Whose::Person {
                    held.0 = Whose::Person;
                }
            }
        }
        let named: BTreeSet<Name> = self.roots.values().flatten().copied().collect();
        self.things.retain(|name, _| named.contains(name));
        Keeping::Kept
    }

    /// Lets go all it holds.
    pub(crate) fn clear(&mut self) {
        self.roots.clear();
        self.things.clear();
    }

    /// Lets go all it holds, and the database.
    pub(crate) fn remove(&mut self) {
        self.clear();
        self.database = Database::None;
    }

    /// Opens the database for a page, and makes it if it is not there.
    pub(crate) fn open(&mut self) -> Sight {
        let sight = self.sight();
        match sight {
            Sight::Sees(_) => self.database = Database::Made,
            Sight::Full | Sight::Barred => {}
        }
        sight
    }

    fn sight(&self) -> Sight {
        match (self.keeping, self.database) {
            (Keeping::Unkept(Unkept::Barred), _) => Sight::Barred,
            (Keeping::Unkept(Unkept::NoRoom), Database::None) => Sight::Full,
            (Keeping::Unkept(Unkept::NoRoom), Database::Made) | (Keeping::Kept, _) => {
                Sight::Sees(self.known())
            }
        }
    }

    pub(crate) fn known(&self) -> Known {
        self.things
            .iter()
            .map(|(name, (whose, _))| (*name, *whose))
            .collect()
    }

    /// What a page that opens is given. The order says nothing, as in the browser, which sorts the printed names.
    pub(crate) fn held(&self) -> Device {
        match self.sight() {
            Sight::Full | Sight::Barred => Device::Barred,
            Sight::Sees(_) => Device::Lasting {
                things: self.things(),
            },
        }
    }

    /// All it holds, also while it lets no page see it.
    pub(crate) fn things(&self) -> Vec<Thing> {
        self.things
            .values()
            .map(|(_, thing)| thing.clone())
            .collect()
    }

    /// What came and went since `known`, if anything did. A thing the person now keeps as theirs comes again.
    pub(crate) fn since(&self, known: &Known) -> Option<Changes> {
        let came: Vec<&(Whose, Thing)> = self
            .things
            .iter()
            .filter(|(name, (whose, _))| match (known.get(name), whose) {
                (None, _) | (Some(Whose::Outside), Whose::Person) => true,
                (Some(Whose::Person), _) | (Some(Whose::Outside), Whose::Outside) => false,
            })
            .map(|(_, held)| held)
            .collect();
        let went: Vec<(&Name, &Whose)> = known
            .iter()
            .filter(|(name, _)| !self.things.contains_key(name))
            .collect();
        let whose = came
            .iter()
            .map(|(whose, _)| whose)
            .chain(went.iter().map(|(_, whose)| *whose))
            .find(|whose| **whose == Whose::Person)
            .map_or(Whose::Outside, |_| Whose::Person);
        (!came.is_empty() || !went.is_empty()).then(|| Changes {
            whose,
            things: came.into_iter().map(|(_, thing)| thing.clone()).collect(),
            gone: went.into_iter().map(|(name, _)| *name).collect(),
        })
    }
}
