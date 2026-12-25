//! Two people's shelves of one store of signed notes: what each has of the other, what waits, and what a device keeps.

use std::collections::{BTreeMap, BTreeSet};

use prodrome::declared::{Declaration, Declared};
use prodrome::event::{Actor, Envelope, Hash, parse_event, seal_hash};
use prodrome::exchange::{Letter, SignedReport};
use prodrome::genesis::{Genesis, mk_genesis};
use prodrome::policy::{Proven, Untrusted};
use prodrome::sign::{KeyAdded, PublicKey, Secret, mk_key_revoked};
use proptest::collection::vec;
use proptest::prelude::*;
use prosopon::kept::Thing;
use prosopon_store::signed::{Holder, Letters, Shelf};

/// A note has a place, and a later note at a place replaces the ones it rests on.
const SCHEMA: &str = "Schema(key='place', events=(\
    Event(name='Noted', fields=(Field(name='place', type=Text()), Field(name='at', type=Instant()), \
    Field(name='actor', type=Text()), Field(name='words', type=Text()))),), registers=(\
    Register(name='words', order=Discrete(), inflationary=False, writes=(Write(event='Noted', field='words'),)),))";

const LIMIT: usize = 64 << 10;

fn secret(of: char) -> Secret {
    Secret::new(&of.to_string().repeat(64)).expect("a seed")
}

fn schema() -> Declaration {
    Declaration::admit(SCHEMA).unwrap_or_else(|refusal| panic!("{}", refusal.detail))
}

fn begun() -> Genesis {
    mk_genesis("notes", &"0".repeat(32)).expect("a genesis")
}

/// The shelf of the holder of `me`, who trusts the root `a` and believes the reports of `them`.
fn shelf(me: char, them: &[char]) -> Shelf<Declared> {
    let root = secret('a');
    let genesis = seal_hash(&Envelope::<Declared>::Genesis(begun()));
    let first = [("ada", 'b'), ("bo", 'c')]
        .into_iter()
        .flat_map(|(actor, of)| {
            let actor = Actor::new(actor).expect("an actor");
            let key = secret(of).public();
            let added = Envelope::KeyAdded(KeyAdded {
                genesis,
                actor,
                key,
            });
            let signed = Envelope::Signed(root.sign(&seal_hash(&added)));
            [added, signed]
        });
    let others = them.iter().map(|them| secret(*them).public());
    Shelf::new(
        schema(),
        begun(),
        secret(me),
        [root.public()],
        first,
        others,
    )
}

fn note(shelf: &mut Shelf<Declared>, actor: &str, place: &str, words: &str) -> Hash {
    let text = format!(
        "Noted(place='{place}', at=datetime(2026, 1, 1, 9, 0, 0), actor='{actor}', words='{words}')"
    );
    let event = parse_event::<Declared>(&schema(), &text).expect("a note");
    shelf.seal(event).expect("sealed")[0]
}

fn root() -> PublicKey {
    secret('a').public()
}

fn names(shelf: &Shelf<Declared>) -> Vec<Hash> {
    let writes = shelf.by(&root()).expect("read");
    writes.iter().map(|write| write.name).collect()
}

fn latest(shelf: &Shelf<Declared>) -> BTreeSet<Hash> {
    let writes = shelf.latest(&root()).expect("read");
    writes.iter().map(|write| write.name).collect()
}

fn with(shelf: &Shelf<Declared>, name: Hash) -> BTreeSet<Holder> {
    let writes = shelf.by(&root()).expect("read");
    let write = writes.into_iter().find(|write| write.name == name);
    write.expect("the write is proved").with
}

fn to(letters: Letters) -> Vec<Letter<SignedReport>> {
    letters.into_values().collect()
}

/// Carries `letters` to `to`, and each answer back, until nobody answers. It gives how many letters went.
fn talk(from: &mut Shelf<Declared>, to_: &mut Shelf<Declared>, letters: Letters) -> usize {
    let (mut carried, mut went, mut here, mut there) = (to(letters), 0, from, to_);
    while !carried.is_empty() {
        went += carried.len();
        assert!(went < 20, "the two answer without end");
        carried = to(there.exchange(carried, LIMIT).expect("exchanged"));
        std::mem::swap(&mut here, &mut there);
    }
    went
}

/// Each letter here has room for a few notes, and bo has no key of ada's yet. What a letter brought is read before the
/// next one goes.
#[test]
fn what_a_letter_brought_can_be_read_before_the_next() {
    let mut ada = shelf('b', &['c']);
    let mut bo = Shelf::new(
        schema(),
        begun(),
        secret('c'),
        [root()],
        [],
        [secret('b').public()],
    );
    for n in 0..60 {
        note(&mut ada, "ada", &format!("place {n}"), &"x".repeat(600));
    }
    let mut letters = to(ada.greet(3 << 10).expect("a letter"));
    while names(&bo).len() < 60 {
        let before = names(&bo).len();
        letters = to(bo.exchange(letters, LIMIT).expect("exchanged"));
        assert!(names(&bo).len() > before, "nothing after {before}");
        letters = to(ada.exchange(letters, 3 << 10).expect("exchanged"));
    }
}

/// Ada and Bo had the history from Cy and never from each other, and it is longer than a letter.
#[test]
fn two_that_share_a_long_history_through_a_third_get_everything() {
    let (mut ada, mut bo, mut cy) = (
        shelf('b', &['c', 'd']),
        shelf('c', &['b', 'd']),
        shelf('d', &['b', 'c']),
    );
    for n in 0..40 {
        note(&mut ada, "ada", "door", &n.to_string());
    }
    let greeting = ada.greet(LIMIT).expect("a letter");
    talk(&mut ada, &mut cy, greeting);
    let greeting = bo.greet(LIMIT).expect("a letter");
    talk(&mut bo, &mut cy, greeting);
    for n in 0..40 {
        note(&mut ada, "ada", "gate", &n.to_string());
        note(&mut bo, "bo", "roof", &n.to_string());
    }
    let limit = 2 << 10;
    let mut letters = to(ada.greet(limit).expect("a letter"));
    let (mut here, mut there) = (&mut ada, &mut bo);
    for _ in 0..100 {
        if latest(here).len() == 3 && latest(here) == latest(there) {
            break;
        }
        letters = to(there.exchange(letters, limit).expect("exchanged"));
        std::mem::swap(&mut here, &mut there);
        if letters.is_empty() {
            letters = to(here.greet(limit).expect("a letter"));
        }
    }
    assert_eq!(latest(&ada).len(), 3);
    assert_eq!(latest(&ada), latest(&bo));
}

#[test]
fn a_write_is_with_whoever_has_said_that_they_have_it() {
    let (mut ada, mut bo) = (shelf('b', &['c']), shelf('c', &['b']));
    let bo_key = Holder::Key(secret('c').public());
    let name = note(&mut ada, "ada", "door", "closed");
    assert_eq!(with(&ada, name), BTreeSet::new());

    let greeting = ada.greet(LIMIT).expect("a letter");
    assert_eq!(with(&ada, name), BTreeSet::new(), "sent is not had");
    talk(&mut ada, &mut bo, greeting);
    assert_eq!(with(&ada, name), [bo_key.clone()].into());
    assert_eq!(names(&bo), [name]);

    ada.kept(&ada.unkept());
    assert_eq!(with(&ada, name), [Holder::Device, bo_key.clone()].into());

    // Bo starts again with nothing: what he has reported once stays reported, and he is given the store again.
    let mut again = shelf('c', &['b']);
    let greeting = again.greet(LIMIT).expect("a letter");
    talk(&mut again, &mut ada, greeting);
    assert_eq!(with(&ada, name), [Holder::Device, bo_key].into());
    assert_eq!(names(&again), [name]);
}

#[test]
fn a_change_without_its_signature_is_with_nobody() {
    let mut ada = shelf('b', &['c']);
    let name = note(&mut ada, "ada", "door", "closed");
    let change = ada.held().print(&name).expect("held");
    ada.kept(&[Thing::from(change)]);
    assert_eq!(with(&ada, name), BTreeSet::new());
}

#[test]
fn a_write_that_was_lost_goes_when_either_side_connects_again() {
    for from_ada in [true, false] {
        let (mut ada, mut bo) = (shelf('b', &['c']), shelf('c', &['b']));
        let greeting = ada.greet(LIMIT).expect("a letter");
        talk(&mut ada, &mut bo, greeting);
        let lost = note(&mut ada, "ada", "door", "red");
        let _: Letters = ada.tell(&[lost]).expect("a letter");
        let told = note(&mut ada, "ada", "roof", "blue");
        let letters = ada.tell(&[told]).expect("a letter");
        assert_eq!(to(letters)[0].prints.len(), 1);

        let (again, other) = if from_ada {
            (&mut ada, &mut bo)
        } else {
            (&mut bo, &mut ada)
        };
        let greeting = again.greet(LIMIT).expect("a letter");
        talk(again, other, greeting);
        assert_eq!(latest(&bo), latest(&ada), "from ada: {from_ada}");
    }
}

/// A page loaded before an update cannot read a letter of this build. What it was writing is on its device, and goes
/// once the page is loaded again.
#[test]
fn a_write_the_device_keeps_goes_after_the_page_is_loaded_again() {
    let (mut ada, mut bo) = (shelf('b', &['c']), shelf('c', &['b']));
    let name = note(&mut ada, "ada", "door", "closed");
    let device = ada.unkept();
    ada.kept(&device);

    let greeting = to(ada.greet(LIMIT).expect("a letter"));
    let new = greeting[0].print();
    let old = new.replace("Begin(", "Report(");
    assert_ne!(old, new);
    Letter::<SignedReport>::parse(&old).expect_err("the word is gone");

    let mut again = shelf('b', &['c']);
    again.join(&device);
    assert_eq!(with(&again, name), [Holder::Device].into());
    let greeting = again.greet(LIMIT).expect("a letter");
    talk(&mut again, &mut bo, greeting);
    assert_eq!(names(&bo), [name]);
}

#[test]
fn two_programs_that_share_nothing_end_each_exchange() {
    // Eve's program reads no note: the text of each is no object there. Its store has another genesis.
    let other = Declaration::admit(&SCHEMA.replace("Noted", "Seen"))
        .unwrap_or_else(|refusal| panic!("{}", refusal.detail));
    let elsewhere = mk_genesis("elsewhere", &"1".repeat(32)).expect("a genesis");
    let mut eve: Shelf<Declared> = Shelf::new(
        other,
        elsewhere,
        secret('d'),
        [root()],
        [],
        [secret('b').public()],
    );
    let mut ada = shelf('b', &['d']);
    note(&mut ada, "ada", "door", "closed");
    let greeting = ada.greet(LIMIT).expect("a letter");
    talk(&mut ada, &mut eve, greeting);
    for _ in 0..3 {
        let due = ada.due(LIMIT).expect("letters");
        assert!(talk(&mut ada, &mut eve, due) <= 3);
        let due = eve.due(LIMIT).expect("letters");
        assert!(talk(&mut eve, &mut ada, due) <= 3);
    }
}

#[test]
fn a_stranger_is_answered_and_not_believed() {
    let (mut ada, mut bo) = (shelf('b', &[]), shelf('c', &['b']));
    let name = note(&mut ada, "ada", "door", "closed");
    let greeting = bo.greet(LIMIT).expect("a letter");
    talk(&mut bo, &mut ada, greeting);
    assert_eq!(names(&bo), [name]);
    assert_eq!(with(&ada, name), BTreeSet::new());
}

/// Someone who does not have a key that the root gave can write, and nobody reads it.
#[test]
fn a_write_that_the_root_does_not_prove_is_not_read() {
    let (mut eve, mut bo) = (shelf('d', &['c']), shelf('c', &['d']));
    let kept = note(&mut bo, "bo", "door", "closed");
    let greeting = bo.greet(LIMIT).expect("a letter");
    talk(&mut bo, &mut eve, greeting);
    note(&mut eve, "ada", "door", "open");
    let greeting = eve.greet(LIMIT).expect("a letter");
    talk(&mut eve, &mut bo, greeting);
    assert_eq!(bo.held().objects().len(), eve.held().objects().len());
    assert_eq!(names(&bo), [kept]);
    assert_eq!(latest(&bo), [kept].into());
}

#[test]
fn a_report_does_not_grow_with_the_store() {
    let (mut ada, mut bo) = (shelf('b', &['c']), shelf('c', &['b']));
    for at in 0..120 {
        let (mine, actor) = [(&mut ada, "ada"), (&mut bo, "bo")]
            .into_iter()
            .nth(at % 2)
            .expect("two");
        note(mine, actor, "door", &at.to_string());
        if at % 10 == 0 {
            let greeting = ada.greet(LIMIT).expect("a letter");
            talk(&mut ada, &mut bo, greeting);
        }
        assert!(
            ada.held().tips().len() < 80,
            "{} tips",
            ada.held().tips().len()
        );
    }
    assert_eq!(
        ada.held()
            .verify(&Proven::new(Untrusted::none(), [root()], ada.held())),
        []
    );
}

/// One step of a run: who writes and where, or a join of the two.
#[derive(Debug, Clone)]
enum Step {
    Write(usize, &'static str),
    Join,
}

fn steps() -> impl Strategy<Value = Vec<Step>> {
    let write = (0..2_usize, prop::sample::select(vec!["door", "gate"]));
    let step =
        prop_oneof![3 => write.prop_map(|(who, at)| Step::Write(who, at)), 1 => Just(Step::Join)];
    vec(step, 0..14)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(16))]

    /// A write replaces exactly what its writer saw at its place, and the Prodrome finds no fault in the store.
    #[test]
    fn a_write_replaces_what_its_writer_saw(run in steps()) {
        let mut both = [shelf('b', &['c']), shelf('c', &['b'])];
        // What each has, by place: the notes that no other note there replaced.
        let mut seen: [BTreeMap<&str, BTreeSet<Hash>>; 2] = Default::default();
        let mut replaced = BTreeSet::new();
        for (at, step) in run.into_iter().enumerate() {
            match step {
                Step::Write(who, place) => {
                    let name = note(&mut both[who], ["ada", "bo"][who], place, &at.to_string());
                    replaced.extend(seen[who].insert(place, [name].into()).unwrap_or_default());
                }
                Step::Join => {
                    let [ada, bo] = &mut both;
                    let greeting = ada.greet(LIMIT).expect("a letter");
                    talk(ada, bo, greeting);
                    let [ada, bo] = &mut seen;
                    for (place, names) in bo.iter() {
                        ada.entry(place).or_default().extend(names);
                    }
                    for names in ada.values_mut() {
                        names.retain(|name| !replaced.contains(name));
                    }
                    bo.clone_from(ada);
                    prop_assert_eq!(both[0].held(), both[1].held());
                }
            }
            for (shelf, seen) in both.iter().zip(&seen) {
                let now: BTreeSet<Hash> = seen.values().flatten().copied().collect();
                prop_assert_eq!(latest(shelf), now);
            }
        }
        for shelf in &both {
            prop_assert_eq!(shelf.held().verify(&Proven::new(Untrusted::none(), [root()], shelf.held())), []);
        }
    }

    /// What was kept is no longer unkept, and another run that joins it, in any order and in two parts, is the same
    /// shelf with nothing to keep.
    #[test]
    fn a_device_gives_back_the_shelf(run in steps(), cut in 0..40_usize) {
        let mut both = [shelf('b', &['c']), shelf('c', &['b'])];
        let mut device = BTreeSet::new();
        for (at, step) in run.into_iter().enumerate() {
            match step {
                Step::Write(who, place) => {
                    note(&mut both[who], ["ada", "bo"][who], place, &at.to_string());
                }
                Step::Join => {
                    let [ada, bo] = &mut both;
                    let greeting = ada.greet(LIMIT).expect("a letter");
                    talk(ada, bo, greeting);
                }
            }
            let things = both[0].unkept();
            both[0].kept(&things);
            prop_assert!(both[0].unkept().is_empty());
            for thing in things {
                prop_assert!(device.insert(thing), "a thing is kept once");
            }
        }
        let things: Vec<Thing> = device.into_iter().collect();
        let (one, two) = things.split_at(cut.min(things.len()));
        let mut again = shelf('b', &['c']);
        again.join(two);
        again.join(one);
        prop_assert_eq!(again.held(), both[0].held());
        for name in names(&both[0]) {
            prop_assert_eq!(with(&again, name), with(&both[0], name));
        }
        prop_assert!(things.is_empty() || again.unkept().is_empty());
    }
}

/// One step of a run of the program that holds `ada`.
#[derive(Debug, Clone)]
enum Arrival {
    Write(usize, &'static str),
    /// Ada, Bo or Eve sends what it has, at most this much in a letter. Eve's key is one that the root did not give.
    Greet(usize, usize),
    /// A letter that is on its way arrives. It can arrive again.
    Deliver(prop::sample::Index),
    /// One object of Bo's arrives alone, so what it rests on can come after it.
    Hand(prop::sample::Index),
    Keep,
    /// The root takes Bo's key back, as of what Ada has.
    Revoke,
    Junk,
}

fn arrivals() -> impl Strategy<Value = Vec<Arrival>> {
    let place = prop::sample::select(vec!["door", "gate"]);
    let limit = prop::sample::select(vec![700, LIMIT]);
    let step = prop_oneof![
        4 => (0..3_usize, place).prop_map(|(who, at)| Arrival::Write(who, at)),
        3 => (0..3_usize, limit).prop_map(|(who, limit)| Arrival::Greet(who, limit)),
        4 => any::<prop::sample::Index>().prop_map(Arrival::Deliver),
        2 => any::<prop::sample::Index>().prop_map(Arrival::Hand),
        2 => Just(Arrival::Keep),
        1 => Just(Arrival::Revoke),
        1 => Just(Arrival::Junk),
    ];
    vec(step, 0..24)
}

/// The revocation of Bo's key over what `shelf` has, and the root's signature of it.
fn revoked(shelf: &Shelf<Declared>) -> [Thing; 2] {
    let genesis = seal_hash(&Envelope::<Declared>::Genesis(begun()));
    let tips = shelf.held().tips().into_iter().collect();
    let actor = Actor::new("bo").expect("an actor");
    let revoked = mk_key_revoked(genesis, tips, actor, secret('c').public()).expect("tips");
    let revoked = Envelope::KeyRevoked(revoked);
    let signed = Envelope::Signed(secret('a').sign(&seal_hash(&revoked)));
    let mut held = shelf.held().clone();
    let both = [revoked, signed].map(|object| (seal_hash(&object), object));
    held.grow(both.clone().into());
    both.map(|(name, _)| held.print(&name).expect("held").into())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(10))]

    /// A shelf keeps its proofs and grows them. After each arrival it reads the same as one that is made at once from
    /// everything it has, so the kept proofs are those of what it holds and of what each holder has.
    #[test]
    fn a_grown_shelf_reads_as_one_made_from_all_it_has(run in arrivals()) {
        let keys = ['b', 'c', 'd'];
        let mut all = [shelf('b', &['c']), shelf('c', &['b']), shelf('d', &['b'])];
        // The letters on their way, each with the one it is for.
        let mut mail: Vec<(usize, Letter<SignedReport>)> = Vec::new();
        let mut device: Vec<Thing> = Vec::new();
        let post = |mail: &mut Vec<_>, letters: Letters| {
            for (key, letter) in letters {
                let to_ = keys.iter().position(|of| secret(*of).public() == key);
                mail.push((to_.expect("one of the three"), letter));
            }
        };
        for (at, step) in run.into_iter().enumerate() {
            match step {
                Arrival::Write(who, place) => {
                    let actor = ["ada", "bo", "ada"][who];
                    note(&mut all[who], actor, place, &at.to_string());
                }
                Arrival::Greet(who, limit) => {
                    let letters = all[who].greet(limit).expect("letters");
                    post(&mut mail, letters);
                }
                Arrival::Deliver(pick) => {
                    if !mail.is_empty() {
                        let (to_, letter) = mail[pick.index(mail.len())].clone();
                        let answers = all[to_].exchange([letter], LIMIT).expect("exchanged");
                        post(&mut mail, answers);
                    }
                }
                Arrival::Hand(pick) => {
                    let things = all[1].unkept();
                    let thing = things[pick.index(things.len())].clone();
                    all[0].join(std::slice::from_ref(&thing));
                    device.push(thing);
                }
                Arrival::Keep => {
                    let things = all[0].unkept();
                    all[0].kept(&things);
                    device.extend(things);
                }
                Arrival::Revoke => {
                    let things = revoked(&all[0]);
                    all[0].join(&things);
                    device.extend(things);
                }
                Arrival::Junk => all[0].join(&[Thing::from(b"no object".to_vec())]),
            }
            let ada = &all[0];
            let mut everything = device.clone();
            everything.extend(ada.unkept());
            let mut fresh = shelf('b', &['c']);
            fresh.join(&everything);
            let mut on_device = shelf('b', &['c']);
            on_device.join(&device);
            prop_assert_eq!(names(ada), names(&fresh));
            prop_assert_eq!(latest(ada), latest(&fresh));
            for name in names(ada) {
                let mut held = with(ada, name);
                let here = held.remove(&Holder::Device);
                let mut read = with(&fresh, name);
                read.remove(&Holder::Device);
                prop_assert_eq!(held, read, "who else has {}", name.to_hex());
                let kept = names(&on_device).contains(&name)
                    && with(&on_device, name).contains(&Holder::Device);
                prop_assert_eq!(here, kept, "the device has {}", name.to_hex());
            }
        }
    }
}

/// The form in which a device holds what another program reported. Devices hold it, so it does not change.
#[test]
fn a_report_is_kept_as_a_line_of_names() {
    let (mut ada, mut bo) = (shelf('b', &['c']), shelf('c', &['b']));
    ada.kept(&ada.unkept());
    let greeting = ada.greet(LIMIT).expect("a letter");
    talk(&mut ada, &mut bo, greeting);
    let [report] = &ada.unkept()[..] else {
        panic!("one report")
    };
    let line = report.text().expect("a text");
    let mut words = line.split(' ');
    assert_eq!(words.next(), Some("has"));
    assert_eq!(words.next(), Some(secret('c').public().as_str()));
    let tips: Vec<String> = ada.held().tips().into_iter().map(Hash::to_hex).collect();
    assert_eq!(words.collect::<Vec<_>>(), tips);
}
