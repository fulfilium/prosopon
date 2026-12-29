//! The laws of a page that may be behind its model. A list of rows hears whole states and changes, asks something at
//! each, and listens to one source for each row; the person presses, looks elsewhere and asks to see what waits. The
//! reference is the same run where nobody looks, so no row is in view and nothing can wait.

use std::collections::{BTreeMap, BTreeSet};

use proptest::prelude::*;
use viewtree::dom::{Dom, fresh};
use viewtree::node::{el, text};
use viewtree::patch::decode;
use viewtree::program::{Hearing, Whose};
use viewtree::state::ObjectKey;
use viewtree::still::{News, Still, still};
use viewtree::{Covered, Node, Program, Runtime, Sealed, Subs, Tag};

#[derive(Clone, Debug)]
enum Msg {
    /// Every row.
    Whole(BTreeMap<u8, u8>),
    /// One more on a row, which is there from then on.
    More(u8),
    /// A press on a row, which is a write until it is answered.
    Press(u8),
    /// The answer to the presses on a row.
    Answer(u8),
    /// The answer to an ask that a model of `of` rows made: one more row. Any model shows on its first row that it heard it.
    Found { of: usize, key: u8 },
}

#[derive(Clone, Debug, PartialEq)]
enum Told {
    Heard(usize),
    Pressed(u8, u8),
    /// A press on a row the model does not hold.
    Gone(u8),
}

struct Rows;

impl Program for Rows {
    type Model = BTreeMap<u8, u8>;
    type Msg = Msg;
    type Effect = Told;
    type Flags = ();
    type Slot = u8;
    type Sub = u8;

    fn init((): ()) -> (Self::Model, Vec<Told>) {
        ((0..4).map(|key| (key, 0)).collect(), Vec::new())
    }

    fn update(model: &mut Self::Model, msg: Msg) -> Vec<Told> {
        vec![match msg {
            Msg::Whole(rows) => {
                *model = rows;
                Told::Heard(model.len())
            }
            Msg::More(key) => {
                let count = model.entry(key).or_default();
                *count = count.wrapping_add(1);
                Told::Heard(model.len())
            }
            Msg::Press(key) => match model.get_mut(&key) {
                Some(count) => {
                    *count = count.wrapping_add(10);
                    Told::Pressed(key, *count)
                }
                None => Told::Gone(key),
            },
            Msg::Answer(key) => {
                if let Some(count) = model.get_mut(&key) {
                    *count %= 10;
                }
                Told::Heard(model.len())
            }
            Msg::Found { of, key } => {
                if model.len() == of {
                    model.entry(key).or_insert(5);
                }
                if let Some(mut first) = model.first_entry() {
                    *first.get_mut() = 7;
                }
                Told::Heard(model.len())
            }
        }]
    }

    fn sealed(model: &Self::Model) -> Sealed {
        let pressed = model.iter().filter(|(_, count)| **count >= 10);
        Sealed {
            unanswered: pressed.map(|(key, _)| ObjectKey(key.to_string())).collect(),
            refused: BTreeSet::new(),
        }
    }

    fn view(model: &Self::Model) -> Node<Msg> {
        page(model, model)
    }

    fn subscriptions(model: &Self::Model) -> Subs<u8, u8> {
        model
            .iter()
            .map(|(&key, &count)| (key, count % 2))
            .collect()
    }
}

/// The rows of `rows` in a page that is otherwise of `now`: a heading that counts, and a line at the foot that comes and
/// goes. No list stands where there is no row.
fn page(rows: &BTreeMap<u8, u8>, now: &BTreeMap<u8, u8>) -> Node<Msg> {
    let list = el(Tag::Ul).rows(rows.iter().map(|(&key, count)| {
        let row = el(Tag::Li).click(Msg::Press(key));
        (key.to_string(), row.child(text(count.to_string())).node())
    }));
    let total: u32 = now.values().copied().map(u32::from).sum();
    let heading = el(Tag::H2).child(text(total.to_string())).node();
    let foot = (total % 2 == 1).then(|| el(Tag::Div).child(text("odd")).node());
    let kids = std::iter::once(heading)
        .chain((!rows.is_empty()).then(|| list.node()))
        .chain(foot);
    kids.fold(el(Tag::Div), viewtree::node::El::child).node()
}

/// What a page of the model `seen` shows: its rows as `rows` has them and the rest of the model `now`, or the rest of
/// `seen` where the list is gone.
fn held(rows: &BTreeMap<u8, u8>, seen: &BTreeMap<u8, u8>, now: &BTreeMap<u8, u8>) -> Node<Msg> {
    page(rows, if now.is_empty() { seen } else { now })
}

/// Whether a page that an answer takes from the first to the second of `page` lacks what it does to the rows of the
/// model, which it takes from the first to the second of `model`: all of it, or its part in one row.
fn drops(page: [&BTreeMap<u8, u8>; 2], model: [&BTreeMap<u8, u8>; 2]) -> bool {
    let [before, with] = page;
    let [was, now] = model;
    if was == now || with == now {
        return false;
    }
    let row = |key| match (was.get(key), now.get(key), before.get(key), with.get(key)) {
        (None, Some(_), _, None) | (Some(_), None, _, Some(_)) => true,
        (old, Some(new), had, Some(row)) => old != Some(new) && row != new && had == Some(row),
        (None, None, ..) | (Some(_), _, _, None) => false,
    };
    before == with || was.keys().chain(now.keys()).any(row)
}

/// The keys of the rows that stand in both models and count something else in `now`.
fn rewritten(was: &BTreeMap<u8, u8>, now: &BTreeMap<u8, u8>) -> BTreeSet<u8> {
    let differs = |(key, count): &(&u8, &u8)| now.get(*key).is_some_and(|to| to != *count);
    was.iter().filter(differs).map(|(&key, _)| key).collect()
}

/// The rows of a page that is of `seen`, but for the rows `told`, which read as they did when they were told.
fn drawn(seen: &BTreeMap<u8, u8>, told: &BTreeMap<u8, u8>) -> BTreeMap<u8, u8> {
    let row = |(&key, &count): (&u8, &u8)| (key, *told.get(&key).unwrap_or(&count));
    seen.iter().map(row).collect()
}

/// What is told after `step`, which was `whose`, on a page that was of `before` while the model was `was` and is `now`:
/// an answer to a write tells the rows that it rewrote, and a step of the person's tells anew those of the told that it
/// changes on their page.
fn retold(
    told: &BTreeMap<u8, u8>,
    step: &Step,
    whose: Whose,
    before: &BTreeMap<u8, u8>,
    [was, now]: [&BTreeMap<u8, u8>; 2],
) -> BTreeMap<u8, u8> {
    let anew = match step {
        Step::Hear(_, Hearing::Reading) if whose == Whose::Person => rewritten(was, now),
        Step::Press(key) => changed(before, Msg::Press(*key), told),
        Step::Hear(msg, Hearing::Asked | Hearing::Own | Hearing::Load) => {
            changed(before, msg.clone(), told)
        }
        Step::Hear(_, Hearing::Reading) | Step::Look(..) | Step::Show => BTreeSet::new(),
    };
    let mut told = told.clone();
    for key in anew {
        match now.get(&key) {
            Some(&count) => told.insert(key, count),
            None => told.remove(&key),
        };
    }
    told
}

/// The told rows that `msg` changes on a page of `before`.
fn changed(before: &BTreeMap<u8, u8>, msg: Msg, told: &BTreeMap<u8, u8>) -> BTreeSet<u8> {
    let mut with = before.clone();
    drop(Rows::update(&mut with, msg));
    let changed = rewritten(before, &with).into_iter();
    changed.filter(|key| told.contains_key(key)).collect()
}

#[derive(Clone, Debug)]
enum Step {
    Hear(Msg, Hearing),
    Press(u8),
    /// What the browser keeps in its place, and the ids in view, as bits.
    Look(Option<u32>, u64),
    Show,
}

fn steps() -> impl Strategy<Value = Vec<Step>> {
    let heard = prop_oneof![
        proptest::collection::btree_map(0u8..6, 0u8..3, 0..6).prop_map(Msg::Whole),
        (0u8..6).prop_map(Msg::More),
        (0u8..6).prop_map(Msg::Answer),
    ];
    let hearing = prop_oneof![
        6 => Just(Hearing::Reading),
        1 => Just(Hearing::Asked),
        1 => Just(Hearing::Own),
        1 => Just(Hearing::Load),
    ];
    let step = prop_oneof![
        4 => (heard, hearing).prop_map(|(msg, hearing)| Step::Hear(msg, hearing)),
        2 => (0u8..6).prop_map(Step::Press),
        3 => (0usize..7, 0u8..9).prop_map(|(of, key)| Step::Hear(Msg::Found { of, key }, Hearing::Asked)),
        2 => (proptest::option::of(1u32..41), any::<u64>()).prop_map(|(anchor, mask)| Step::Look(anchor, mask)),
        1 => Just(Step::Show),
    ];
    proptest::collection::vec(step, 0..16)
}

fn ids(mask: u64) -> Vec<u32> {
    (1..=40).filter(|id| mask >> (id - 1) & 1 == 1).collect()
}

/// A page with its reader: what is drawn, what the host listens to and what it was told, each from the frames alone.
struct Page {
    runtime: Runtime<Rows>,
    dom: Dom,
    subs: Subs<u8, u8>,
    told: Vec<Told>,
    /// The rows that answers to writes rewrote, as they read then, while the page is behind.
    answered: BTreeMap<u8, u8>,
}

impl Page {
    fn open() -> Self {
        let (runtime, first) = Runtime::<Rows>::start(());
        let mut page = Self {
            runtime,
            dom: Dom::default(),
            subs: Subs::new(),
            told: first.effects,
            answered: BTreeMap::new(),
        };
        page.subs.apply(&first.subs);
        page.draw(&first.patches);
        page
    }

    fn draw(&mut self, patches: &[u8]) {
        self.dom.apply(&decode(patches).expect("patches read back"));
    }

    fn rows(&self) -> BTreeMap<u8, u8> {
        drawn(self.runtime.seen(), &self.answered)
    }

    /// Whose step it was.
    fn take(&mut self, step: &Step) -> Whose {
        let (before, was) = (self.runtime.seen().clone(), self.runtime.model().clone());
        let whose = self.step(step);
        let models = [&was, self.runtime.model()];
        self.answered = retold(&self.answered, step, whose, &before, models);
        if self.runtime.waiting() == 0 {
            self.answered.clear();
        }
        whose
    }

    fn step(&mut self, step: &Step) -> Whose {
        let (frame, whose) = match step {
            Step::Hear(msg, hearing) => {
                self.runtime
                    .hear(msg.clone(), *hearing, &Covered::default())
            }
            Step::Press(key) => (self.runtime.own(Msg::Press(*key)), Whose::Person),
            Step::Look(anchor, mask) => {
                let patches = self.runtime.look(*anchor, &ids(*mask));
                self.draw(&patches);
                return Whose::Person;
            }
            Step::Show => {
                let patches = self.runtime.apply();
                self.draw(&patches);
                return Whose::Person;
            }
        };
        self.draw(&frame.patches);
        self.subs.apply(&frame.subs);
        self.told.extend(frame.effects);
        whose
    }
}

proptest! {
    /// The model, the effects and the listeners do not depend on the reader.
    #[test]
    fn a_reader_changes_only_the_page(steps in steps()) {
        let (mut read, mut unread) = (Page::open(), Page::open());
        for step in &steps {
            read.take(step);
            if !matches!(step, Step::Look(..)) {
                unread.take(step);
            }
            prop_assert_eq!(read.runtime.model(), unread.runtime.model());
            prop_assert_eq!(&read.told, &unread.told);
            prop_assert_eq!(&read.subs, &unread.subs);
            prop_assert_eq!(unread.runtime.waiting(), 0);
        }
    }

    /// Only rows wait: at every step the rest of the page is of the model now. The count is what the two pictures and the
    /// window say, and a page opened anew is drawn the same.
    #[test]
    fn only_rows_wait_and_the_count_is_of_two_views(steps in steps()) {
        let mut page = Page::open();
        for step in &steps {
            page.take(step);
            let seen = held(&page.rows(), page.runtime.seen(), page.runtime.model());
            let now = Rows::view(page.runtime.model());
            prop_assert_eq!(page.dom.page(), fresh(&seen));
            let mut anew = Dom::default();
            anew.apply(&decode(&page.runtime.fresh()).expect("patches read back"));
            prop_assert_eq!(anew.page(), fresh(&seen));
            let rows = match page.runtime.waiting() {
                0 => {
                    prop_assert_eq!(page.runtime.seen(), page.runtime.model());
                    continue;
                }
                rows => rows,
            };
            prop_assert_eq!(still(&seen, &now, page.runtime.window()), Still::Waiting { rows });
        }
    }

    /// A message moves the model that the lists of the page are of only where it is the person's: what they do, what
    /// answers an ask of theirs, and a source's first message. A reading does not, also one that answers a write of
    /// theirs, whose rows read at once as the model has them. Then the page is of the model now where that moves nothing
    /// in view, or where the message answers an ask and the page would lack what it does to the rows of the model now.
    /// An answer that the page's own model drops is on the page all the same.
    #[test]
    fn a_message_lets_in_nothing_else(steps in steps()) {
        let mut page = Page::open();
        for step in &steps {
            let (before, was) = (page.runtime.seen().clone(), page.runtime.model().clone());
            let told = page.answered.clone();
            let mut with = before.clone();
            let whose = page.take(step);
            let now = page.runtime.model();
            let msg = match step {
                Step::Press(key) => Some(Msg::Press(*key)),
                Step::Hear(msg, Hearing::Asked | Hearing::Own | Hearing::Load) => Some(msg.clone()),
                Step::Hear(_, Hearing::Reading) => None,
                Step::Look(..) | Step::Show => continue,
            };
            if let Some(msg) = msg {
                drop(Rows::update(&mut with, msg));
            }
            let asked = matches!(step, Step::Hear(_, Hearing::Asked));
            let after = retold(&told, step, whose, &before, [&was, now]);
            let older = drawn(&before, &told);
            let newer = drawn(&with, &after);
            let dropped = asked && drops([&older, &newer], [&was, now]);
            if let Step::Hear(Msg::Found { of, key }, Hearing::Asked) = step {
                let brought = was.len() == *of && !was.contains_key(key);
                prop_assert!(!brought || page.runtime.seen().contains_key(key));
            }
            if asked && newer == older && now != &was {
                prop_assert_eq!(page.runtime.seen(), now);
            }
            let shown = match still(&held(&newer, &with, now), &Rows::view(now), page.runtime.window()) {
                Still::Waiting { .. } if !dropped => &with,
                Still::Waiting { .. } | Still::Taken => now,
            };
            prop_assert_eq!(page.runtime.seen(), shown);
        }
    }

    /// A state that speaks of a write of the person's is heard as it would be without it, and then all that waited is let
    /// in: what the message itself draws is news only where it was before.
    #[test]
    fn a_word_on_a_write_is_the_message_and_then_show(steps in steps(), ends in any::<bool>()) {
        let (mut page, mut plain) = (Page::open(), Page::open());
        for (at, step) in steps.iter().enumerate() {
            plain.take(step);
            if let Step::Hear(msg, hearing) = step {
                let name = ObjectKey(at.to_string());
                let write = BTreeSet::from([name.clone()]);
                page.runtime.pend(name, []);
                let (includes, ends) = if ends { (BTreeSet::new(), write) } else { (write, BTreeSet::new()) };
                let (frame, whose) = page.runtime.hear(msg.clone(), *hearing, &Covered { includes, ends });
                page.draw(&frame.patches);
                plain.take(&Step::Show);
                prop_assert_eq!(whose, Whose::Person);
            } else {
                page.take(step);
            }
            prop_assert_eq!(page.runtime.seen(), plain.runtime.seen());
            prop_assert_eq!(page.dom.page(), plain.dom.page());
            prop_assert_eq!(page.runtime.news(), plain.runtime.news());
        }
    }

    /// What the person lets in is the model now, and nothing waits after it.
    #[test]
    fn show_draws_the_model_now(steps in steps()) {
        let mut page = Page::open();
        for step in &steps {
            page.take(step);
        }
        page.take(&Step::Show);
        prop_assert_eq!(page.dom.page(), fresh(&Rows::view(page.runtime.model())));
        prop_assert_eq!(page.runtime.waiting(), 0);
    }
}

/// What the reader knows of, kept by the reader: the rows the page opened with, those that their own steps, the answers to
/// their asks and a load drew, those that a change of their own on another device drew and that did not wait before, and
/// each that was in view while the page drew it.
struct Book(BTreeSet<u8>);

impl Book {
    fn drawn(model: &BTreeMap<u8, u8>) -> BTreeSet<u8> {
        model.keys().copied().collect()
    }

    /// `before` is the model of the page before `step`, and `was` the model then.
    fn note(
        &mut self,
        before: &BTreeMap<u8, u8>,
        was: &BTreeMap<u8, u8>,
        step: &Step,
        whose: Whose,
        answered: &BTreeMap<u8, u8>,
        page: &Page,
    ) {
        let mut with = before.clone();
        match step {
            Step::Press(key) => drop(Rows::update(&mut with, Msg::Press(*key))),
            Step::Hear(msg, Hearing::Asked) => {
                drop(Rows::update(&mut with, msg.clone()));
                let now = page.runtime.model();
                // Then the page lets in what waited, and a row that waited is news also where the answer would draw it.
                let older = drawn(before, answered);
                let after = retold(answered, step, whose, before, [was, now]);
                if drops([&older, &drawn(&with, &after)], [was, now]) {
                    with.clone_from(now);
                    with.retain(|key, _| !was.contains_key(key));
                }
            }
            Step::Hear(msg, Hearing::Load) => drop(Rows::update(&mut with, msg.clone())),
            Step::Hear(msg, Hearing::Own) => {
                drop(Rows::update(&mut with, msg.clone()));
                with.retain(|key, _| before.contains_key(key) || !was.contains_key(key));
            }
            Step::Look(..) => {
                let window = page.runtime.window().paths();
                self.0.extend(
                    window
                        .iter()
                        .map(|path| path[0].parse::<u8>().expect("a key")),
                );
            }
            Step::Hear(_, Hearing::Reading) | Step::Show => {}
        }
        self.0
            .extend(Self::drawn(&with).difference(&Self::drawn(before)));
        let page = Self::drawn(page.runtime.seen());
        self.0.retain(|key| page.contains(key));
    }

    fn lacks(&self, page: &Page) -> BTreeSet<u8> {
        let runtime = &page.runtime;
        let there = &Self::drawn(runtime.seen()) | &Self::drawn(runtime.model());
        &there - &self.0
    }
}

proptest! {
    /// The reader is told of each row that they do not know of, wherever it fell, and of no other.
    #[test]
    fn news_is_what_the_reader_does_not_know(steps in steps()) {
        let mut page = Page::open();
        let mut book = Book(Book::drawn(page.runtime.seen()));
        for step in &steps {
            let before = page.runtime.seen().clone();
            let was = page.runtime.model().clone();
            let answered = page.answered.clone();
            let whose = page.take(step);
            book.note(&before, &was, step, whose, &answered, &page);
            let told = match page.runtime.news() {
                News::New { rows } => rows,
                News::None => 0,
                News::Changed { rows } => {
                    prop_assert_eq!(rows, page.runtime.waiting());
                    0
                }
            };
            prop_assert_eq!(told as usize, book.lacks(&page).len());
        }
        // "Show" goes to each of them in turn, first row first.
        page.take(&Step::Show);
        let mut left = book.lacks(&page).len();
        while page.runtime.next_new().is_some() {
            left -= 1;
            let told = if left == 0 { News::None } else { News::New { rows: u32::try_from(left).expect("few") } };
            prop_assert_eq!(page.runtime.news(), told);
        }
        prop_assert_eq!(left, 0);
    }
}

/// A press on a row the model has lost: the row answers on the page and leaves when the person lets it, and the program
/// asks what the model now says of it.
#[test]
fn a_press_on_a_lost_row() {
    let mut page = Page::open();
    page.take(&Step::Look(None, u64::MAX));
    let without = BTreeMap::from([(0, 0), (1, 0), (3, 0)]);
    page.take(&Step::Hear(Msg::Whole(without.clone()), Hearing::Reading));
    assert_eq!(page.runtime.waiting(), 1);

    page.take(&Step::Press(2));
    assert_eq!(page.told, [Told::Heard(3), Told::Gone(2)]);
    assert_eq!(page.runtime.model(), &without);
    assert_eq!(page.runtime.seen().get(&2), Some(&10));
    assert_eq!(
        page.dom.page(),
        fresh(&held(&page.rows(), page.runtime.seen(), &without))
    );
    assert_eq!(page.runtime.waiting(), 1);

    page.take(&Step::Show);
    assert_eq!(page.dom.page(), fresh(&Rows::view(&without)));
}

/// The message that answers a press brings a row above those in view: the pressed row answers, and the row waits.
#[test]
fn an_answer_waits_with_what_it_brings() {
    let mut page = Page::open();
    page.take(&Step::Press(1));
    page.take(&Step::Look(None, u64::MAX));
    let with = BTreeMap::from([(0, 0), (1, 0), (2, 0), (3, 0), (4, 0)]);
    let mut moved = with.clone();
    moved.remove(&0);
    page.take(&Step::Hear(Msg::Whole(moved), Hearing::Reading));
    assert_eq!(
        page.rows(),
        BTreeMap::from([(0, 0), (1, 0), (2, 0), (3, 0)])
    );
    assert_eq!(page.runtime.seen().get(&1), Some(&10));
    assert_eq!(
        page.dom.page(),
        fresh(&held(
            &page.rows(),
            page.runtime.seen(),
            page.runtime.model()
        ))
    );
    assert!(page.runtime.waiting() > 0);

    // A later reading that edits the told row waits, and so does one that takes it away.
    let told = page.rows();
    let mut edited = page.runtime.model().clone();
    edited.insert(1, 2);
    page.take(&Step::Hear(Msg::Whole(edited.clone()), Hearing::Reading));
    assert_eq!(page.rows(), told);
    edited.remove(&1);
    page.take(&Step::Hear(Msg::Whole(edited), Hearing::Reading));
    assert_eq!(page.rows(), told);
    assert_eq!(
        page.dom.page(),
        fresh(&held(&told, page.runtime.seen(), page.runtime.model()))
    );

    // The answered row keeps its new words when the page is looked at again.
    page.take(&Step::Look(None, u64::MAX));
    assert_eq!(
        page.dom.page(),
        fresh(&held(
            &page.rows(),
            page.runtime.seen(),
            page.runtime.model()
        ))
    );
}

proptest! {
    /// A hidden page paints nothing, and its model, effects and listeners are those of a drawn page. Shown again it is
    /// the view of the model now, and the reader is told of the rows that readings brought and they never saw: the rows
    /// that each step of another kind finds there, or that the return does, beside those there were before the readings
    /// and those on the page when it was hidden.
    #[test]
    fn a_hidden_page_is_the_view_of_the_model_when_it_is_shown(before in steps(), hidden in steps()) {
        let (mut page, mut drawn) = (Page::open(), Page::open());
        for step in &before {
            page.take(step);
            drawn.take(step);
        }
        while page.runtime.next_new().is_some() {}
        let left = page.dom.page();
        let kept = Book::drawn(page.runtime.seen());
        let mut had = kept.clone();
        let mut news = BTreeSet::new();
        page.runtime.hide();
        // The host looks at no hidden page.
        for step in hidden.iter().filter(|step| matches!(step, Step::Hear(..) | Step::Press(_))) {
            let found = Book::drawn(page.runtime.model());
            page.take(step);
            drawn.take(step);
            match step {
                Step::Press(_) | Step::Hear(_, Hearing::Asked | Hearing::Own | Hearing::Load) => {
                    news.extend(&found - &had);
                    had = Book::drawn(page.runtime.model());
                }
                Step::Hear(_, Hearing::Reading) | Step::Look(..) | Step::Show => {}
            }
            prop_assert_eq!(page.runtime.model(), drawn.runtime.model());
            prop_assert_eq!(&page.told, &drawn.told);
            prop_assert_eq!(&page.subs, &drawn.subs);
            prop_assert_eq!(&page.dom.page(), &left);
        }
        page.take(&Step::Show);
        prop_assert_eq!(page.dom.page(), fresh(&Rows::view(page.runtime.model())));
        prop_assert_eq!(page.runtime.waiting(), 0);
        let now = Book::drawn(page.runtime.model());
        news.extend(&now - &had);
        news.retain(|key| now.contains(key) && !kept.contains(key));
        let told = if news.is_empty() { News::None } else { News::New { rows: u32::try_from(news.len()).expect("few") } };
        prop_assert_eq!(page.runtime.news(), told);
    }
}
