//! A store with the page's own facts beside it: the product of two stores, of which the second has one holder, the device.
//! The device's letter is the letters of both in one, so the device takes them in one write. A page that closes at any
//! moment opens again as it was after one of its writes, and no order between the two is written anywhere.

use std::collections::{BTreeMap, BTreeSet};

use prosopon::kept::{Given, Line};
use prosopon::{Facts, Name, Root, Thing};
use viewtree::replica::{Answered, End, Folds, Heads, Joined, Keeps, Over, Own, Since, Store};
use viewtree::state::{Holder, ObjectKey, Part, Wait};

/// Whether the device has a fact of the page's.
#[derive(Clone, Copy, PartialEq, Eq)]
enum There {
    /// It said so.
    Has,
    /// It was to be told, and has not answered.
    Perhaps,
}

/// `S`, and the facts `F` of the page itself. Every other holder than the device is told what `S` tells it, and nothing
/// that another says can be a fact of the page's own.
#[derive(Clone)]
pub struct Alongside<S, F> {
    store: S,
    facts: F,
    /// The facts that this page knows the device to have, or that it may have. Each says no more than `facts`, so one that
    /// is not among the roots of `facts` is not needed.
    there: BTreeMap<Name, There>,
}

impl<S, F: Facts> Alongside<S, F> {
    #[must_use]
    pub fn new(store: S, facts: F) -> Self {
        let mut new = Self {
            store,
            facts,
            there: BTreeMap::new(),
        };
        new.tells();
        new
    }

    /// The store that the page shares.
    #[must_use]
    pub fn store(&self) -> &S {
        &self.store
    }

    /// The device is told the roots of the facts from now on.
    fn tells(&mut self) {
        for root in self.facts.roots() {
            let name = root.thing.name();
            self.there.entry(name).or_insert(There::Perhaps);
        }
    }

    fn needed(&self) -> BTreeSet<Name> {
        let roots = self.facts.roots();
        roots.iter().map(|root| root.thing.name()).collect()
    }

    /// All the roots, if there is one that the device is not known to have. They take the place of every fact that is not
    /// needed any more. What a write removes is always covered by what the same write brings, so a page may be wrong about
    /// what the device has: another tab may have removed a root that this one was told of.
    fn lacking(&self) -> Vec<Root> {
        let needed = self.needed();
        let has = |name: &Name| self.there.get(name) == Some(&There::Has);
        if needed.iter().all(has) {
            return Vec::new();
        }
        let there = self.there.keys().copied();
        let instead: Vec<Name> = there.filter(|name| !needed.contains(name)).collect();
        let roots = self.facts.roots().into_iter();
        roots
            .map(|root| Root {
                instead: instead.clone(),
                ..root
            })
            .collect()
    }

    /// The device has these things. Another tab may have brought them.
    fn has(&mut self, things: &[Thing]) {
        for thing in things {
            if let Some(facts) = F::read(thing) {
                self.facts = self.facts.clone().join(facts);
                self.there.insert(thing.name(), There::Has);
            }
        }
        self.tells();
    }

    /// A write brought these things. One that brought the last of what was lacking took away what is not needed, but for
    /// what it brought itself: that is not needed when another tab had a later fact meanwhile, and the next write takes it
    /// away. What another tab brought back since the letter left stays on the device, and says nothing new.
    fn wrote(&mut self, things: &[Thing]) {
        self.has(things);
        let needed = self.needed();
        let brought: BTreeSet<Name> = things.iter().map(Thing::name).collect();
        if self.lacking().is_empty() && !needed.is_disjoint(&brought) {
            self.there
                .retain(|name, _| needed.contains(name) || brought.contains(name));
        }
    }
}

impl<S: Store<Letter = Vec<Given>, Answer = Line>, F: Facts> Store for Alongside<S, F> {
    type Event = S::Event;
    type Letter = Vec<Given>;
    type Answer = Line;

    fn seal(&mut self, event: &S::Event, at: u64, over: Over<'_>) -> Result<ObjectKey, String> {
        self.store.seal(event, at, over)
    }

    fn hold(
        &mut self,
        events: &[S::Event],
        at: u64,
        over: Over<'_>,
        wait: &Wait,
    ) -> Result<ObjectKey, String> {
        self.store.hold(events, at, over, wait)
    }

    fn waits(&self) -> Vec<(ObjectKey, Wait)> {
        self.store.waits()
    }

    fn end(&mut self, wait: &ObjectKey, end: End) -> Result<(), String> {
        self.store.end(wait, end)
    }

    fn alone(&mut self) -> Result<(), String> {
        self.store.alone()
    }

    fn letters(&self) -> Result<BTreeMap<Holder, Vec<Given>>, String> {
        let mut letters = self.store.letters()?;
        letters
            .entry(Holder::Device)
            .or_default()
            .extend(self.lacking().into_iter().map(Given::Root));
        Ok(letters)
    }

    fn gives(letter: &Vec<Given>) -> bool {
        S::gives(letter)
    }

    fn join(&mut self, from: &Holder, answer: &Line) -> Result<Joined, String> {
        let joined = self.store.join(from, answer)?;
        match (from, answer) {
            (Holder::Device, Line::Opened { things } | Line::Heard { things }) => self.has(things),
            (Holder::Device, Line::Took { things }) => self.wrote(things),
            // A fact goes only when another took its place, and that one came.
            (Holder::Device, Line::Signed { .. } | Line::Gone { .. }) | (Holder::Other(_), _) => {}
        }
        Ok(joined)
    }

    fn own(&self) -> Result<Vec<Own<S::Event>>, String> {
        self.store.own()
    }

    fn heads(&self) -> Result<Heads, String> {
        self.store.heads()
    }

    fn under(
        &self,
        heads: &Heads,
        names: &BTreeSet<ObjectKey>,
    ) -> Result<BTreeSet<ObjectKey>, String> {
        self.store.under(heads, names)
    }

    fn since(&self, old: &Heads, new: &Heads) -> Result<Since<S::Event>, String> {
        self.store.since(old, new)
    }
}

impl<P: Part<Event = S::Event>, S, F: Facts> Folds<P> for Alongside<S, F>
where
    S: Folds<P> + Store<Letter = Vec<Given>, Answer = Line>,
{
    fn fold(&self) -> Result<Option<Answered<P::Value>>, String> {
        self.store.fold()
    }
}

impl<S: Store<Letter = Vec<Given>, Answer = Line>, F: Facts> Keeps for Alongside<S, F> {
    type Facts = F;

    fn facts(&self) -> &F {
        &self.facts
    }

    fn learn(&mut self, facts: F) {
        self.facts = self.facts.clone().join(facts);
        self.tells();
    }
}
