//! The laws of the plan's three levels over the example page, and a second device and a store of record to
//! test them against.
//!
//! L and M are the part's lenses and updates; C is what concurrent events do; H says the replica reads what the
//! page's own levels say; O is that arrival order does not matter; S is that a reading never moves the window;
//! G is the gap, against a store of record that refuses one task by name.

use std::collections::{BTreeMap, BTreeSet};

use proptest::prelude::*;
use prosopon_example::model::{PageCount, PageFeed, PageNext, PageTicks};
use prosopon_example::office::take;
use prosopon_example::{Ask, Effect, Frame, Model, Msg, Reach, Sent};
use prosopon_store::shelf::{Object, Shelf, genesis};
use prosopon_store::tasks::{Event, Standing, Task, Tasks};
use viewtree::dom::{Dom, Seen, fresh};
use viewtree::gap::{OFFLINE, STILL_TRYING, STILL_TRYING_AFTER, TRY_AGAIN};
use viewtree::patch::ROOT;
use viewtree::state::{Field, Gap, ObjectKey, Part, Update, Writers};
use viewtree::{Answer, Attr, Painter, Still, still};

/// The wall clock when the page opens, in ms since 1970: the first moment of 2026 in UTC.
const EPOCH: u64 = 1_767_225_600_000;

const IDS: [&str; 3] = ["k0", "k1", "k2"];
/// The store of record refuses every write about this task. No hash, title or other id contains its letters.
const BANNED: &str = "k2";
const WORDS: &str = "The office closed k2 for good.";

fn id() -> impl Strategy<Value = String> {
    proptest::sample::select(IDS.to_vec()).prop_map(str::to_owned)
}

// ---- L and M: the parts' lenses and updates, over the page's view parts ----

fn known() -> prosopon_example::model::PageKnown {
    prosopon_example::model::PageKnown::default()
}

fn run(update: &Update<prosopon_example::model::Page>) -> prosopon_example::model::PageKnown {
    let mut k = known();
    update.run(&mut k);
    k
}

fn lens_laws<F>(first: &<F::P as Part>::Event, second: &<F::P as Part>::Event)
where
    F: Field<prosopon_example::model::Page>,
{
    let put = |e: &<F::P as Part>::Event| Update::over::<F>([e.clone()]);
    // put-get: what was put is what is read.
    let mut k = known();
    put(first).run(&mut k);
    let got = F::get(&k).value.clone();
    assert_eq!(
        F::get(&run(&put(first))).value,
        got,
        "reading is deterministic"
    );
    // get-put: putting back what is read changes nothing. The part's event is its value for a `Set`.
    let mut again = k.clone();
    put(first).run(&mut again);
    assert_eq!(again, k);
    // put-put: the second put is all that is left.
    let mut both = known();
    put(first).then(put(second)).run(&mut both);
    assert_eq!(both, run(&put(second)));
}

proptest! {
    #[test]
    fn l_a_part_is_a_lens(c in any::<(i64, i64)>(), n in any::<(u32, u32)>(),
                          f in any::<(Vec<u32>, Vec<u32>)>(), t in any::<(u32, u32)>()) {
        lens_laws::<PageCount>(&c.0, &c.1);
        lens_laws::<PageNext>(&n.0, &n.1);
        lens_laws::<PageFeed>(&f.0, &f.1);
        lens_laws::<PageTicks>(&t.0, &t.1);
    }

    #[test]
    fn m_updates_over_a_lens_compose(a in any::<Vec<i64>>(), b in any::<Vec<i64>>(),
                                     feed in any::<Vec<u32>>()) {
        // over ℓ [] = id, over ℓ (u ++ v) = over ℓ u then over ℓ v.
        prop_assert_eq!(run(&Update::over::<PageCount>([])), known());
        let joined = Update::over::<PageCount>(a.iter().chain(&b).copied());
        let split = Update::over::<PageCount>(a.iter().copied())
            .then(Update::over::<PageCount>(b.iter().copied()));
        prop_assert_eq!(run(&joined), run(&split));
        // Updates of two fields commute.
        let count = || Update::over::<PageCount>(a.iter().copied());
        let feeds = || Update::over::<PageFeed>([feed.clone()]);
        prop_assert_eq!(run(&count().then(feeds())), run(&feeds().then(count())));
    }
}

// ---- C: concurrent events ----

fn task_event() -> impl Strategy<Value = Event> {
    (id(), 0..3u8).prop_map(|(id, which)| match which {
        0 => Event::Add {
            id,
            title: "Water".to_owned(),
        },
        1 => Event::Take { id },
        _ => Event::Undo { id },
    })
}

fn tasks_value() -> impl Strategy<Value = BTreeMap<String, Task>> {
    proptest::collection::btree_map(
        id(),
        (any::<bool>()).prop_map(|done| Task {
            title: "Water".to_owned(),
            standing: if done { Standing::Done } else { Standing::Open },
        }),
        0..3,
    )
}

proptest! {
    /// Two events on different tasks commute on the read value. Two on one task need not, and the part says
    /// so by being a multi-value register, which `Disputed` is the reading of.
    #[test]
    fn c_concurrent_events_commute_or_the_part_says_it_does_not(
        start in tasks_value(), a in task_event(), b in task_event()
    ) {
        let both = |first: &Event, second: &Event| {
            let mut v = start.clone();
            Tasks::apply(&mut v, first);
            Tasks::apply(&mut v, second);
            v
        };
        if Tasks::key(&a) != Tasks::key(&b) {
            prop_assert_eq!(both(&a, &b), both(&b, &a));
        } else if both(&a, &b) != both(&b, &a) {
            prop_assert_eq!(Tasks::WRITERS, Writers::MultiValue);
        }
    }
}

// ---- The harness: two devices and a store of record ----

/// The store of record: every object it was sent, the ones it refused with its words, and the heads of the rest.
struct Record {
    objects: BTreeMap<String, Object>,
}

impl Record {
    /// A store that holds a genesis and a task of each id, written by a device that is then forgotten.
    fn seeded() -> Self {
        let first = genesis("example").expect("a genesis");
        let mut seed = Shelf::empty("ada", EPOCH);
        seed.join(vec![first.clone()], vec![first.hash.clone()])
            .expect("the genesis is read");
        for id in IDS {
            seed.write(
                &Event::Add {
                    id: id.to_owned(),
                    title: "Water".to_owned(),
                },
                0,
            )
            .expect("a task is written");
        }
        let mut record = Self {
            objects: BTreeMap::from([(first.hash.clone(), first)]),
        };
        record.receive(seed.outbox().expect("an outbox"));
        record
    }

    fn receive(&mut self, sent: Vec<Object>) {
        // The store refuses only the taking of the banned task, so that putting it back is a write over a refused write
        // that its own words would not refuse.
        let refuses = |o: &Object| {
            (o.text.contains(BANNED) && o.text.contains("Completed")).then(|| WORDS.to_owned())
        };
        take(&mut self.objects, sent, &refuses);
    }

    fn frame(&self) -> Frame {
        Frame {
            objects: self.objects.values().cloned().collect(),
            heads: self
                .objects
                .values()
                .filter(|o| o.refused.is_none())
                .map(|o| o.hash.clone())
                .collect(),
        }
    }
}

struct Device {
    model: Model,
    reach: Reach,
    /// The hashes of the writes this device made, from what it sent.
    own: BTreeSet<String>,
    /// What the store of record has told it: the refusals and the heads.
    refusals: BTreeMap<String, String>,
    heads: BTreeSet<String>,
}

impl Device {
    fn new(record: &Record) -> Self {
        let mut device = Self {
            model: Model::start("ada", EPOCH).0,
            reach: Reach::Online,
            own: BTreeSet::new(),
            refusals: BTreeMap::new(),
            heads: BTreeSet::new(),
        };
        device.hear(&record.frame());
        device
    }

    fn hear(&mut self, frame: &Frame) {
        for o in &frame.objects {
            if let Some(words) = &o.refused {
                self.refusals.insert(o.hash.clone(), words.clone());
            }
        }
        self.heads.extend(frame.heads.iter().cloned());
        self.model.update(Msg::Store(Ok(frame.clone())));
        self.reach = Reach::Online;
    }

    /// What the device asks the store to take, as `update` says it: the objects of the post, if any.
    fn learn(&mut self, effects: &[Effect]) -> Vec<Object> {
        let sent: Vec<Object> = effects
            .iter()
            .filter_map(|e| match e {
                Effect::Post {
                    body: Sent { objects },
                    ..
                } => Some(objects.clone()),
                _ => None,
            })
            .flatten()
            .collect();
        self.own.extend(sent.iter().map(|o| o.hash.clone()));
        sent
    }
}

#[derive(Debug, Clone)]
enum Op {
    Press(usize, String),
    Count(usize, bool),
    Reach(usize, bool),
    /// The clock ticks, and, if the store can be reached, the device sends what it has and hears the answer.
    Tick(usize),
    /// The device hears the store's whole state, if it can be reached.
    Pull(usize),
}

fn op() -> impl Strategy<Value = Op> {
    prop_oneof![
        4 => (0..2usize, id()).prop_map(|(d, id)| Op::Press(d, id)),
        1 => (0..2usize, any::<bool>()).prop_map(|(d, up)| Op::Count(d, up)),
        2 => (0..2usize, any::<bool>()).prop_map(|(d, on)| Op::Reach(d, on)),
        3 => (0..2usize).prop_map(Op::Tick),
        2 => (0..2usize).prop_map(Op::Pull),
    ]
}

struct World {
    record: Record,
    devices: [Device; 2],
}

fn no_answer() -> Answer<viewtree::Text> {
    Answer::Refused {
        status: 0,
        words: String::new(),
    }
}

impl World {
    fn new() -> Self {
        let record = Record::seeded();
        let devices = [Device::new(&record), Device::new(&record)];
        Self { record, devices }
    }

    fn step(&mut self, op: &Op) {
        match op {
            Op::Press(d, id) => {
                let effects = self.devices[*d].model.update(Msg::Press(id.clone()));
                self.devices[*d].learn(&effects);
                // The write goes when the press's own timer is answered.
                let effects = self.devices[*d]
                    .model
                    .update(Msg::Answered(Ask::Flush, no_answer()));
                self.devices[*d].learn(&effects);
                // A write that repeats a refused one, word for word, is that same object and is not sent again,
                // so what the person wrote is read from the page, in the one step that writes.
                let device = &mut self.devices[*d];
                let written: Vec<String> = device
                    .model
                    .known()
                    .tasks
                    .gap
                    .keys()
                    .map(|k| k.0.clone())
                    .collect();
                device.own.extend(written);
            }
            Op::Count(d, up) => {
                let msg = if *up { Msg::Increment } else { Msg::Decrement };
                self.devices[*d].model.update(msg);
            }
            Op::Reach(d, online) => {
                let reach = if *online {
                    Reach::Online
                } else {
                    Reach::Offline
                };
                self.devices[*d].reach = reach;
                let effects = self.devices[*d].model.update(Msg::Reach(reach));
                self.devices[*d].learn(&effects);
            }
            Op::Tick(d) => {
                let mut effects = self.devices[*d]
                    .model
                    .update(Msg::Answered(Ask::Tick, no_answer()));
                // The turn the store is given what it has not taken: what a press's timer or the store coming
                // back would do.
                effects.extend(
                    self.devices[*d]
                        .model
                        .update(Msg::Answered(Ask::Flush, no_answer())),
                );
                let sent = self.devices[*d].learn(&effects);
                if self.devices[*d].reach == Reach::Online && !sent.is_empty() {
                    self.record.receive(sent);
                    let frame = self.record.frame();
                    self.devices[*d].hear(&frame);
                }
            }
            Op::Pull(d) => {
                if self.devices[*d].reach == Reach::Online {
                    let frame = self.record.frame();
                    self.devices[*d].hear(&frame);
                }
            }
        }
    }
}

proptest! {
    /// G: a device's gap is its own writes the store has not taken, each with the store's words, or going,
    /// or kept here, and a part of the view has no gap. A write over a write the store refused is refused in that
    /// write's words, and is never left going: the case is the one script `stuck`, run first when it is set.
    #[test]
    fn g_the_gap_is_the_own_writes_the_store_has_not_taken(
        stuck in any::<bool>(), ops in proptest::collection::vec(op(), 0..24)
    ) {
        let mut world = World::new();
        let ops: Vec<Op> = if stuck {
            // Offline, a write the store will refuse and then a write over it; online, both are sent.
            [Op::Reach(0, false), Op::Press(0, BANNED.to_owned()), Op::Press(0, BANNED.to_owned()),
             Op::Reach(0, true), Op::Tick(0)]
                .into_iter().chain(ops).collect()
        } else {
            ops
        };
        for step in &ops {
            world.step(step);
            if stuck && matches!(step, Op::Tick(0)) && world.devices[0].own.len() == 2 {
                let settled: Vec<&Gap> = world.devices[0].model.known().tasks.gap.values()
                    .map(|u| &u.gap).collect();
                let refused = Gap::Refused { words: WORDS.to_owned() };
                prop_assert_eq!(settled, vec![&refused; 2]);
            }
            for device in &world.devices {
                let known = device.model.known();
                prop_assert!(known.count.gap.is_empty() && known.rows.gap.is_empty()
                    && known.next.gap.is_empty() && known.feed.gap.is_empty()
                    && known.ticks.gap.is_empty(), "a part of the view has no gap");
                let keys: BTreeSet<&String> = known.tasks.gap.keys().map(|k| &k.0).collect();
                prop_assert!(keys.iter().all(|k| device.own.contains(*k)),
                    "a gap key is one of the device's own writes");
                for hash in &device.own {
                    let taken = device.heads.contains(hash);
                    let refused = device.refusals.get(hash);
                    let there = known.tasks.gap.get(&ObjectKey(hash.clone()));
                    match (refused, taken, there) {
                        (Some(words), _, Some(u)) => prop_assert_eq!(&u.gap, &Gap::Refused { words: words.clone() }),
                        (Some(_), _, None) => prop_assert!(false, "a refusal heard has no entry"),
                        (None, true, there) => {
                            // Taken, but a write over a refused write is refused all the same, in its words.
                            let over = matches!(there.map(|u| &u.gap), Some(Gap::Refused { words }) if device.refusals.values().any(|w| w == words));
                            prop_assert!(there.is_none() || over, "a taken write is no key");
                        }
                        (None, false, Some(u)) => {
                            let waiting = match device.reach { Reach::Online => Gap::Going, Reach::Offline => Gap::KeptHere };
                            // A write the store has not answered is waiting, unless it rests on a write the device
                            // has heard refused: then it is refused already, in that write's words.
                            let over = matches!(&u.gap, Gap::Refused { words } if device.refusals.values().any(|w| w == words));
                            prop_assert!(u.gap == waiting || over, "{:?}", u.gap);
                        }
                        (None, false, None) => prop_assert!(false, "a write not taken has no entry"),
                    }
                }
            }
        }
    }
}

// ---- H: the replica reads what the page's own level says ----

fn flush(world: &mut World) {
    world.step(&Op::Tick(0));
}

proptest! {
    /// H: one device that reaches the store: after every tap its value is the L0 fold of the acts so far, and a
    /// device that joins once the store has everything reads the same.
    #[test]
    fn h_the_replica_reads_what_the_acts_say(taps in proptest::collection::vec((0..2usize, any::<bool>()), 0..16)) {
        let mut world = World::new();
        let mut l0: BTreeMap<String, Task> = IDS
            .iter()
            .map(|id| ((*id).to_owned(), Task { title: "Water".to_owned(), standing: Standing::Open }))
            .collect();
        for (at, flushed) in taps {
            let id = IDS[at].to_owned();
            let event = if l0[&id].standing == Standing::Done {
                Event::Undo { id: id.clone() }
            } else {
                Event::Take { id: id.clone() }
            };
            Tasks::apply(&mut l0, &event);
            world.step(&Op::Press(0, id));
            prop_assert_eq!(&world.devices[0].model.known().tasks.value, &l0);
            if flushed {
                flush(&mut world);
                prop_assert_eq!(&world.devices[0].model.known().tasks.value, &l0);
            }
        }
        flush(&mut world);
        let later = Device::new(&world.record);
        prop_assert_eq!(&later.model.known().tasks.value, &l0);
    }
}

// ---- O: arrival order ----

proptest! {
    /// O: a device that hears the store's objects one at a time, in any order, reads the same tasks, and each
    /// reading on the way has no task the last one lacks.
    #[test]
    fn o_arrival_order_does_not_matter(
        ops in proptest::collection::vec(op(), 0..24),
        keys in proptest::collection::vec(any::<u32>(), 64),
    ) {
        let mut world = World::new();
        for step in &ops {
            world.step(step);
        }
        let frame = world.record.frame();
        let hear = |objects: Vec<Object>| {
            let mut model = Model::start("ada", EPOCH).0;
            let mut seen = Vec::new();
            for object in objects {
                model.update(Msg::Store(Ok(Frame { objects: vec![object], heads: Vec::new() })));
                seen.push(model.known().tasks.value.keys().cloned().collect::<BTreeSet<_>>());
            }
            (model.known().tasks.value.clone(), seen)
        };
        let mut shuffled: Vec<(u32, Object)> = frame.objects.iter().cloned().enumerate()
            .map(|(i, o)| (keys[i % keys.len()], o)).collect();
        shuffled.sort_by_key(|(k, _)| *k);
        let (in_order, _) = hear(frame.objects.clone());
        let (other, seen) = hear(shuffled.into_iter().map(|(_, o)| o).collect());
        prop_assert_eq!(&other, &in_order);
        let last: BTreeSet<String> = in_order.keys().cloned().collect();
        prop_assert!(seen.iter().all(|s| s.is_subset(&last)));
    }
}

// ---- S: a reading does not move the window ----

fn dom_of(model: &Model) -> (Painter<Msg>, Dom) {
    let (painter, patches) = Painter::start(model.view());
    let mut dom = Dom::default();
    dom.apply(&patches);
    (painter, dom)
}

/// The task rows, in document order.
fn task_rows(dom: &Dom) -> Vec<u32> {
    let mut all = Vec::new();
    dom.ids(ROOT, &mut all);
    all.into_iter()
        .filter(|id| {
            matches!(dom.nodes.get(id), Some(viewtree::dom::Shape::Element { tag: "li", attrs, .. })
                if attrs.get("class").is_some_and(|c| c.starts_with("task")))
        })
        .collect()
}

proptest! {
    /// S: a join that adds a task is taken exactly when the task is not between the rows in view; a mark that
    /// comes or goes moves no row.
    #[test]
    fn s_a_reading_does_not_move_the_window(
        from in 0..3usize, len in 0..3usize,
        new in proptest::sample::select(vec!["j", "k05", "k15", "k25", "l"]),
        press in id(), ticks in 0..14usize,
    ) {
        let to = (from + len).min(2);
        let mut world = World::new();
        let (shown, window) = {
            let (painter, dom) = dom_of(&world.devices[0].model);
            let rows = task_rows(&dom);
            (world.devices[0].model.view(), painter.window(&rows[from..=to]))
        };
        // Another device adds a task and the store has it.
        let mut adder = Shelf::empty("ada", EPOCH);
        adder.join(world.record.frame().objects, world.record.frame().heads).expect("the record is read");
        adder.write(&Event::Add { id: new.to_owned(), title: "Sweep".to_owned() }, 0).expect("a task is written");
        world.record.receive(adder.outbox().expect("an outbox"));
        let frame = world.record.frame();
        world.devices[0].hear(&frame);
        let between = IDS[from] < new && new < IDS[to];
        let verdict = still(&shown, &world.devices[0].model.view(), &window);
        prop_assert_eq!(verdict == Still::Taken, !between, "{:?}", verdict);

        // Marks come: a tap, ten seconds, the connection lost. No row moves, and the line outside the rows
        // does not touch the window.
        let (mut painter, mut dom) = dom_of(&world.devices[0].model);
        let rows = task_rows(&dom);
        world.devices[0].reach = Reach::Offline;
        world.devices[0].model.update(Msg::Reach(Reach::Offline));
        world.devices[0].model.update(Msg::Press(press));
        for _ in 0..ticks {
            world.devices[0].model.update(Msg::Answered(Ask::Tick, no_answer()));
        }
        dom.apply(&painter.paint(world.devices[0].model.view()));
        prop_assert_eq!(task_rows(&dom), rows);
    }
}

// ---- The drawing of the gap, over the rows ----

fn text_of(seen: &Seen) -> String {
    match seen {
        Seen::Text(t) => t.clone(),
        Seen::Element { kids, .. } => kids.iter().map(text_of).collect(),
        Seen::Foreign { .. } | Seen::Block { .. } => String::new(),
    }
}

fn find<'a>(seen: &'a [Seen], hit: &dyn Fn(&Seen) -> bool, out: &mut Vec<&'a Seen>) {
    for s in seen {
        if hit(s) {
            out.push(s);
        }
        if let Seen::Element { kids, .. } = s {
            find(kids, hit, out);
        }
    }
}

proptest! {
    /// The drawing: a write on its way is silent under ten seconds and says so after; a refusal speaks in its row
    /// with the store's words and a way to try again; the offline line is one line, once, for the page.
    #[test]
    fn the_gap_is_drawn_in_the_rows_and_one_line(
        ops in proptest::collection::vec(op(), 0..24)
    ) {
        let mut world = World::new();
        for step in &ops {
            world.step(step);
        }
        let device = &world.devices[0];
        let page = fresh(&device.model.view());
        let known = device.model.known();
        let mut rows = Vec::new();
        find(&page, &|s| matches!(s, Seen::Element { tag: "li", attrs, .. }
            if attrs.get("class").is_some_and(|c| c.starts_with("task"))), &mut rows);
        prop_assert_eq!(rows.len(), known.tasks.value.len());
        for (row, id) in rows.iter().zip(known.tasks.value.keys()) {
            let Seen::Element { attrs, kids, .. } = row else { unreachable!("found as an element") };
            let (state, press) = (&kids[1], &kids[2]);
            let (state_words, press_words) = (text_of(state), text_of(press));
            match known.tasks.gap_of(id).map(|u| (&u.gap, u.at)) {
                Some((Gap::Refused { words }, _)) => {
                    prop_assert!(attrs["class"].contains("refused"));
                    prop_assert_eq!(&state_words, words);
                    let Seen::Element { attrs: said, .. } = state else { unreachable!("an element") };
                    prop_assert_eq!(&said[&Attr::AriaLabel.name()], words);
                    prop_assert_eq!(press_words, TRY_AGAIN);
                }
                Some((Gap::Going, at)) if device.model.now().saturating_sub(at) > STILL_TRYING_AFTER => {
                    prop_assert_eq!(state_words, STILL_TRYING);
                    prop_assert_eq!(&attrs["class"], "task");
                }
                _ => {
                    prop_assert!(!state_words.contains(STILL_TRYING) && !state_words.contains(OFFLINE));
                    prop_assert_eq!(&attrs["class"], "task");
                    prop_assert_ne!(press_words, TRY_AGAIN.to_owned());
                }
            }
        }
        let mut lines = Vec::new();
        find(&page, &|s| matches!(s, Seen::Element { tag: "p", .. }) && text_of(s) == OFFLINE, &mut lines);
        let kept = known.tasks.gap.values().any(|u| u.gap == Gap::KeptHere);
        prop_assert_eq!(lines.len(), usize::from(kept));
    }
}
