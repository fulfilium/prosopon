//! A page's own facts beside a store of words, in tabs that close at any moment, on one device.

use std::collections::{BTreeMap, BTreeSet};

use proptest::collection::vec;
use proptest::prelude::*;
use prosopon::kept::Line;
use prosopon::{Facts, Name, Root, Thing};
use prosopon_store::Alongside;
use viewtree::Whose;
use viewtree::replica::{Heads, Joined, Keeps as _, Own, Store};
use viewtree::state::{Holder, ObjectKey};

/// The page's seat and its place, of which the later replaces the earlier.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Held {
    seat: Option<u8>,
    place: Option<u8>,
}

impl Held {
    fn both(at: u8) -> Self {
        Self {
            seat: Some(at),
            place: Some(at),
        }
    }

    fn of<'a>(things: impl IntoIterator<Item = &'a Thing>) -> Self {
        let facts = things.into_iter().filter_map(Self::read);
        facts.fold(Self::default(), Self::join)
    }

    fn has(&self, other: &Self) -> bool {
        self.clone().join(other.clone()) == *self
    }
}

impl Facts for Held {
    fn read(thing: &Thing) -> Option<Self> {
        let (kind, at) = thing.text().ok()?.split_once(' ')?;
        let at = Some(at.parse().ok()?);
        match kind {
            "seat" => Some(Self {
                seat: at,
                place: None,
            }),
            "place" => Some(Self {
                seat: None,
                place: at,
            }),
            _ => None,
        }
    }

    fn join(self, other: Self) -> Self {
        Self {
            seat: self.seat.max(other.seat),
            place: self.place.max(other.place),
        }
    }

    fn roots(&self) -> Vec<Root> {
        let seat = self.seat.map(|at| format!("seat {at}"));
        let place = self.place.map(|at| format!("place {at}"));
        let facts = seat.into_iter().chain(place).map(Thing::from);
        facts.map(|fact| Root::of(Whose::Person, fact)).collect()
    }
}

/// Words, and which of them the device has.
#[derive(Clone, Default)]
struct Words(BTreeMap<Thing, bool>);

fn word(at: u8) -> Thing {
    Thing::from(format!("word {at}"))
}

impl Store for Words {
    type Event = u8;
    type Letter = Vec<Root>;
    type Answer = Line;

    fn seal(&mut self, event: &u8, _: u64) -> Result<ObjectKey, String> {
        self.0.entry(word(*event)).or_insert(false);
        Ok(ObjectKey(event.to_string()))
    }
    fn letters(&self) -> Result<BTreeMap<Holder, Vec<Root>>, String> {
        let lacks = self.0.iter().filter(|(_, has)| !**has);
        let roots = lacks.map(|(word, _)| Root::of(Whose::Person, word.clone()));
        Ok(BTreeMap::from([(Holder::Device, roots.collect())]))
    }
    fn gives(letter: &Vec<Root>) -> bool {
        !letter.is_empty()
    }
    fn join(&mut self, _: &Holder, answer: &Line) -> Result<Joined, String> {
        let (Line::Opened { things } | Line::Heard { things } | Line::Took { things }) = answer;
        let words = things.iter().filter(|thing| Held::read(thing).is_none());
        self.0.extend(words.map(|word| (word.clone(), true)));
        Ok(Joined::Brought)
    }
    fn own(&self) -> Result<Vec<Own<u8>>, String> {
        Ok(Vec::new())
    }
    fn heads(&self) -> Result<Heads, String> {
        Ok(Heads::new())
    }
    fn history(&self, _: &Heads) -> Result<BTreeSet<ObjectKey>, String> {
        Ok(BTreeSet::new())
    }
}

type Page = Alongside<Words, Held>;

/// A page that has written nothing keeps nothing yet.
fn open(kept: &BTreeMap<Name, Thing>) -> Page {
    let mut page = Page::new(Words::default(), Held::default());
    let things = kept.values().cloned().collect();
    hears(&mut page, Line::Opened { things });
    page
}

fn hears(page: &mut Page, line: Line) {
    page.join(&Holder::Device, &line).expect("joins");
}

fn letter(page: &Page) -> Vec<Root> {
    let mut letters = page.letters().expect("read");
    letters.remove(&Holder::Device).expect("the device's")
}

/// The device's one write.
fn keep(kept: &mut BTreeMap<Name, Thing>, letter: &[Root]) {
    for name in letter.iter().flat_map(|root| &root.instead) {
        kept.remove(name);
    }
    let things = letter.iter().map(|root| root.thing.clone());
    kept.extend(things.map(|thing| (thing.name(), thing)));
}

#[derive(Debug, Clone, Copy)]
enum Step {
    /// The page learns a seat and a place, and writes a word that needs them.
    Learns(usize, u8),
    /// The letter goes to the device, if none is on its way.
    Posts(usize),
    /// The device writes the letter that is on its way, and all tabs are told.
    Keeps(usize),
    /// The same, but a reader is told nothing.
    KeepsUntold(usize),
    Refuses(usize),
    /// The tab is loaded again. The letter on its way is lost whole.
    Opens(usize),
}

fn steps(tabs: usize) -> impl Strategy<Value = Vec<Step>> {
    let tab = 0..tabs;
    let step = prop_oneof![
        (tab.clone(), 0..9_u8).prop_map(|(tab, at)| Step::Learns(tab, at)),
        tab.clone().prop_map(Step::Posts),
        tab.clone().prop_map(Step::Keeps),
        tab.clone().prop_map(Step::KeepsUntold),
        tab.clone().prop_map(Step::Refuses),
        tab.prop_map(Step::Opens),
    ];
    vec(step, 0..40)
}

struct Desk {
    kept: BTreeMap<Name, Thing>,
    tabs: Vec<(Page, Option<Vec<Root>>)>,
}

impl Desk {
    fn new(tabs: usize) -> Self {
        let kept = BTreeMap::new();
        let tabs = (0..tabs).map(|_| (open(&kept), None)).collect();
        Self { kept, tabs }
    }

    fn writes(&mut self, tab: usize, told: bool) {
        let Some(letter) = self.tabs[tab].1.take() else {
            return;
        };
        keep(&mut self.kept, &letter);
        let things: Vec<Thing> = letter.into_iter().map(|root| root.thing).collect();
        for (nth, (page, _)) in self.tabs.iter_mut().enumerate() {
            let things = things.clone();
            if nth == tab {
                hears(page, Line::Took { things });
            } else if told {
                hears(page, Line::Heard { things });
            }
        }
    }

    fn step(&mut self, step: Step) {
        match step {
            Step::Learns(tab, at) => {
                let page = &mut self.tabs[tab].0;
                page.learn(Held::both(at));
                page.seal(&at, 0).expect("sealed");
            }
            Step::Posts(tab) => {
                let (page, on_its_way) = &mut self.tabs[tab];
                let letter = letter(page);
                if !letter.is_empty() {
                    on_its_way.get_or_insert(letter);
                }
            }
            Step::Keeps(tab) => self.writes(tab, true),
            Step::KeepsUntold(tab) => self.writes(tab, false),
            Step::Refuses(tab) => self.tabs[tab].1 = None,
            Step::Opens(tab) => self.tabs[tab] = (open(&self.kept), None),
        }
    }

    fn settle(&mut self) {
        for tab in 0..self.tabs.len() {
            self.writes(tab, true);
            self.step(Step::Posts(tab));
            self.writes(tab, true);
        }
    }

    fn read(&self) -> Held {
        Held::of(self.kept.values())
    }
}

proptest! {
    /// No write leaves the device with a word whose seat it does not have, or with less than it had.
    #[test]
    fn a_word_is_never_kept_without_its_facts(steps in steps(2)) {
        let mut desk = Desk::new(2);
        for step in steps {
            let before = desk.read();
            desk.step(step);
            let now = desk.read();
            prop_assert!(now.has(&before));
            for at in 0..9 {
                if desk.kept.contains_key(&word(at).name()) {
                    prop_assert!(now.has(&Held::both(at)), "word {at} with {now:?}");
                }
            }
        }
    }

    #[test]
    fn the_device_has_what_the_tabs_have(steps in steps(2)) {
        let mut desk = Desk::new(2);
        steps.into_iter().for_each(|step| desk.step(step));
        desk.settle();
        for (page, _) in &desk.tabs {
            prop_assert!(letter(page).is_empty());
            prop_assert!(desk.read().has(page.facts()));
        }
    }

    /// The page asks once more for what is needed, and the device has nothing else of the facts.
    #[test]
    fn a_later_fact_takes_the_place_of_every_earlier_one(steps in steps(1)) {
        let mut desk = Desk::new(1);
        steps.into_iter().for_each(|step| desk.step(step));
        desk.settle();
        desk.step(Step::Learns(0, 9));
        desk.settle();
        let facts = desk.kept.values().filter(|thing| Held::read(thing).is_some());
        let facts: BTreeSet<Name> = facts.map(Thing::name).collect();
        let roots = Held::both(9).roots();
        prop_assert_eq!(facts, roots.iter().map(|root| root.thing.name()).collect());
    }
}

/// A fact is the page's own: another person who sends one is not believed.
#[test]
fn only_the_device_tells_a_fact() {
    let mut page = open(&BTreeMap::new());
    let bo = Holder::Other("bo".to_owned());
    let things = vec![Thing::from("seat 7".to_owned())];
    page.join(&bo, &Line::Heard { things }).expect("joins");
    assert_eq!(page.facts(), &Held::default());
}
