//! A page's own facts beside a store of words, in tabs that close at any moment, on one device.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Debug;

use proptest::collection::vec;
use proptest::prelude::*;
use proptest::test_runner::TestCaseResult;
use prosopon::kept::Line;
use prosopon::{Facts, Given, Name, Root, Thing};
use prosopon_store::Alongside;
use viewtree::Whose;
use viewtree::replica::{End, Heads, Joined, Keeps as _, Over, Own, Since, Store};
use viewtree::state::{Holder, ObjectKey, Wait};

/// Facts that the words of a page rest on.
trait Needed: Facts + PartialEq + Debug {
    fn by(word: u8) -> Self;

    fn has(&self, other: &Self) -> bool {
        self.clone().join(other.clone()) == *self
    }
}

/// The page's seat and its place, of which the later replaces the earlier.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Held {
    seat: Option<u8>,
    place: Option<u8>,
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

impl Needed for Held {
    fn by(at: u8) -> Self {
        Self {
            seat: Some(at),
            place: Some(at),
        }
    }
}

/// Numbers, kept two in a thing from the greatest down. A number more moves the cuts, so the things that a set is kept as
/// are not among those of a greater set.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Pairs(BTreeSet<u8>);

impl Facts for Pairs {
    fn read(thing: &Thing) -> Option<Self> {
        let numbers = thing.text().ok()?.strip_prefix("pair ")?.split(' ');
        numbers
            .map(str::parse)
            .collect::<Result<_, _>>()
            .ok()
            .map(Self)
    }

    fn join(mut self, other: Self) -> Self {
        self.0.extend(other.0);
        self
    }

    fn roots(&self) -> Vec<Root> {
        let numbers: Vec<String> = self.0.iter().map(u8::to_string).collect();
        let pairs = numbers
            .rchunks(2)
            .map(|pair| format!("pair {}", pair.join(" ")));
        pairs
            .map(|pair| Root::of(Whose::Person, pair.into()))
            .collect()
    }
}

impl Needed for Pairs {
    fn by(at: u8) -> Self {
        Self(BTreeSet::from([at]))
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
    type Letter = Vec<Given>;
    type Answer = Line;

    fn seal(&mut self, event: &u8, _: u64, _: Over<'_>) -> Result<ObjectKey, String> {
        self.0.entry(word(*event)).or_insert(false);
        Ok(ObjectKey(event.to_string()))
    }
    fn hold(&mut self, _: &[u8], _: u64, _: Over<'_>, _: &Wait) -> Result<ObjectKey, String> {
        Err("no word waits".to_owned())
    }
    fn waits(&self) -> Vec<(ObjectKey, Wait)> {
        Vec::new()
    }
    fn end(&mut self, _: &ObjectKey, _: End) -> Result<(), String> {
        Ok(())
    }
    fn alone(&mut self) -> Result<(), String> {
        Ok(())
    }
    fn letters(&self) -> Result<BTreeMap<Holder, Vec<Given>>, String> {
        let lacks = self.0.iter().filter(|(_, has)| !**has);
        let roots = lacks.map(|(word, _)| Given::Root(Root::of(Whose::Person, word.clone())));
        Ok(BTreeMap::from([(Holder::Device, roots.collect())]))
    }
    fn gives(letter: &Vec<Given>) -> bool {
        !letter.is_empty()
    }
    fn join(&mut self, _: &Holder, answer: &Line) -> Result<Joined, String> {
        let things: &[Thing] = match answer {
            Line::Opened { things }
            | Line::Heard { things }
            | Line::Took { things }
            | Line::Signed { things } => things,
            Line::Gone { names: _ } => &[],
        };
        let words = things
            .iter()
            .filter(|thing| thing.text().is_ok_and(|text| text.starts_with("word")));
        self.0.extend(words.map(|word| (word.clone(), true)));
        Ok(Joined::Brought)
    }
    fn own(&self) -> Result<Vec<Own<u8>>, String> {
        Ok(Vec::new())
    }
    fn heads(&self) -> Result<Heads, String> {
        Ok(Heads::new())
    }
    fn under(&self, _: &Heads, _: &BTreeSet<ObjectKey>) -> Result<BTreeSet<ObjectKey>, String> {
        Ok(BTreeSet::new())
    }
    fn since(&self, _: &Heads, _: &Heads) -> Result<Since<u8>, String> {
        Ok(Since::Over(Vec::new()))
    }
}

type Page<F> = Alongside<Words, F>;

/// A page that has written nothing keeps nothing yet.
fn open<F: Facts>(kept: &BTreeMap<Name, Thing>) -> Page<F> {
    let mut page = Page::new(Words::default(), F::default());
    let things = kept.values().cloned().collect();
    hears(&mut page, &Line::Opened { things });
    page
}

fn hears<F: Facts>(page: &mut Page<F>, line: &Line) {
    page.join(&Holder::Device, line).expect("joins");
}

fn letter<F: Facts>(page: &Page<F>) -> Vec<Root> {
    let mut letters = page.letters().expect("read");
    let given = letters.remove(&Holder::Device).expect("the device's");
    let roots = given.into_iter().map(|given| match given {
        Given::Root(root) => root,
        given @ (Given::Unsigned(_) | Given::Replace { .. }) => panic!("{given:?}"),
    });
    roots.collect()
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
    /// The device writes it, and only the tab that asked is told.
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

struct Desk<F> {
    kept: BTreeMap<Name, Thing>,
    tabs: Vec<(Page<F>, Option<Vec<Root>>)>,
}

impl<F: Needed> Desk<F> {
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
                hears(page, &Line::Took { things });
            } else if told {
                hears(page, &Line::Heard { things });
            }
        }
    }

    fn step(&mut self, step: Step) {
        match step {
            Step::Learns(tab, at) => {
                let page = &mut self.tabs[tab].0;
                page.learn(F::by(at));
                page.seal(&at, 0, Over::Screen(&page.heads().expect("heads")))
                    .expect("sealed");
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

    fn steps(&mut self, steps: &[Step]) {
        for &step in steps {
            self.step(step);
        }
    }

    /// Twice, since a tab may hear from a later one what neither has written yet.
    fn settle(&mut self) {
        let tabs = 0..self.tabs.len();
        for tab in tabs.clone().chain(tabs) {
            self.writes(tab, true);
            self.step(Step::Posts(tab));
            self.writes(tab, true);
        }
    }

    fn read(&self) -> F {
        F::of(self.kept.values())
    }
}

fn a_word_is_never_kept_without_its_facts<F: Needed>(steps: &[Step]) -> TestCaseResult {
    let mut desk = Desk::<F>::new(2);
    for &step in steps {
        let before = desk.read();
        desk.step(step);
        let now = desk.read();
        prop_assert!(now.has(&before), "{before:?}, then {now:?}");
        for at in 0..9 {
            if desk.kept.contains_key(&word(at).name()) {
                prop_assert!(now.has(&F::by(at)), "word {at} with {now:?}");
            }
        }
    }
    Ok(())
}

fn the_device_has_what_the_tabs_have<F: Needed>(steps: &[Step]) -> TestCaseResult {
    let mut desk = Desk::<F>::new(2);
    desk.steps(steps);
    desk.settle();
    for (page, _) in &desk.tabs {
        prop_assert!(letter(page).is_empty());
        prop_assert!(desk.read().has(page.facts()));
    }
    Ok(())
}

/// The page asks once more for what is needed, and the device has nothing else of the facts.
fn later_facts_take_the_place_of_every_earlier_one<F: Needed>(
    tabs: usize,
    steps: &[Step],
) -> TestCaseResult {
    let mut desk = Desk::<F>::new(tabs);
    desk.steps(steps);
    desk.settle();
    desk.step(Step::Learns(0, 9));
    desk.settle();
    let facts = desk.kept.values().filter(|thing| F::read(thing).is_some());
    let facts: BTreeSet<Name> = facts.map(Thing::name).collect();
    let roots = desk.tabs[0].0.facts().roots();
    prop_assert_eq!(facts, roots.iter().map(|root| root.thing.name()).collect());
    Ok(())
}

proptest! {
    #[test]
    fn of_a_seat_and_a_place(two in steps(2), one in steps(1)) {
        a_word_is_never_kept_without_its_facts::<Held>(&two)?;
        the_device_has_what_the_tabs_have::<Held>(&two)?;
        later_facts_take_the_place_of_every_earlier_one::<Held>(1, &one)?;
    }

    #[test]
    fn of_numbers_in_pairs(two in steps(2), one in steps(1)) {
        a_word_is_never_kept_without_its_facts::<Pairs>(&two)?;
        the_device_has_what_the_tabs_have::<Pairs>(&two)?;
        later_facts_take_the_place_of_every_earlier_one::<Pairs>(1, &one)?;
    }
}

/// A page's letter arrives after another tab's later one. A part of it is needed still and a part is not, and the page's
/// next write takes that part away.
#[test]
fn what_a_late_letter_brought_goes_with_the_next() -> TestCaseResult {
    let early = [3, 4, 5].map(|at| Step::Learns(0, at));
    let later = [2, 3, 4, 5].map(|at| Step::Learns(1, at));
    let keeps = [Step::Posts(1), Step::Keeps(1), Step::Keeps(0)];
    let late = [&early[..], &[Step::Posts(0)], &later, &keeps].concat();
    later_facts_take_the_place_of_every_earlier_one::<Pairs>(2, &late)
}

/// A fact is the page's own: another person who sends one is not believed.
#[test]
fn only_the_device_tells_a_fact() {
    let mut page: Page<Held> = open(&BTreeMap::new());
    let bo = Holder::Other("bo".to_owned());
    let things = vec![Thing::from("seat 7".to_owned())];
    page.join(&bo, &Line::Heard { things }).expect("joins");
    assert_eq!(page.facts(), &Held::default());
}
