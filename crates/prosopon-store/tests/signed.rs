//! Two people's shelves of one store of signed notes: what each has of the other, what waits, and what a device keeps.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::{Deref, DerefMut};
use std::sync::atomic::{AtomicU64, Ordering};

use prodrome::change::mk_change;
use prodrome::dag::Dag;
use prodrome::declared::{Datum, Declaration, Declared};
use prodrome::event::{Actor, Envelope, Hash, canonical_envelope, parse_event, seal_hash};
use prodrome::exchange::{Letter, SignedReport};
use prodrome::fpl::{datetime_of, parse_iso};
use prodrome::genesis::{Genesis, mk_genesis};
use prodrome::literal::{Datetime, Value, print_literal};
use prodrome::policy::{Proven, Untrusted};
use prodrome::schema::Schema;
use prodrome::sign::{PublicKey, Secret, mk_key_revoked};
use proptest::collection::vec;
use proptest::prelude::*;
use prosopon::kept::{Device, Given, Line, Thing};
use prosopon_store::office::{Case, Judges, Office, Record, Verdict};
use prosopon_store::people::{People, meet, person};
use prosopon_store::proof::{Keys, Proves, Session, Signed, Writer, added, signed, signed_by};
use prosopon_store::server::{Gives, Says, Server, genesis_named, server};
use prosopon_store::shelf::{Recorded, Shelf};
use prosopon_store::tells::Sent;
use serde_json::json;
use viewtree::Whose;
use viewtree::laws::moves_on;
use viewtree::replica::{Needs, Over, Store as _};
use viewtree::state::{Holder, Kept, ObjectKey, Part, Said, Standing, Writers};

/// A note has a place, and a later note at a place replaces the ones it rests on.
const SCHEMA: &str = "Schema(key='place', events=(\
    Event(name='Noted', fields=(Field(name='place', type=Text()), Field(name='at', type=Instant()), \
    Field(name='actor', type=Text()), Field(name='words', type=Text()))),), registers=(\
    Register(name='words', order=Discrete(), inflationary=False, writes=(Write(event='Noted', field='words'),)),))";

/// The notes. A program that is `ELSEWHERE` has another word for one, and reads none of these.
struct Notes<const ELSEWHERE: bool>;

impl<const ELSEWHERE: bool> Part for Notes<ELSEWHERE> {
    type Value = BTreeMap<String, String>;
    /// A place, and the words there.
    type Event = (String, String);
    type Key = String;
    const WRITERS: Writers = Writers::MultiValue;
    fn apply(value: &mut Self::Value, (place, words): &Self::Event) {
        value.insert(place.clone(), words.clone());
    }
    fn key((place, _): &Self::Event) -> String {
        place.clone()
    }
}

impl<const ELSEWHERE: bool> Notes<ELSEWHERE> {
    const NOTED: &str = if ELSEWHERE { "Seen" } else { "Noted" };

    fn vocabulary() -> Declaration {
        Declaration::admit(&SCHEMA.replace("Noted", Self::NOTED)).expect("admits")
    }
}

impl<const ELSEWHERE: bool> Recorded for Notes<ELSEWHERE> {
    type Kind = Declared;
    fn print((place, words): &Self::Event, at: Datetime, actor: &str) -> Result<String, String> {
        let at = print_literal(&Value::Datetime(at));
        let noted = Self::NOTED;
        Ok(format!(
            "{noted}(place='{place}', at={at}, actor='{actor}', words='{words}')"
        ))
    }
    fn event(noted: &Declared) -> Option<Self::Event> {
        let [Datum::Text(place), _, _, Datum::Text(words)] = noted.data() else {
            return None;
        };
        Some((place.clone(), words.clone()))
    }
}

/// The program of a person, and the secret that their device has.
#[derive(Clone)]
struct Notebook<const E: bool> {
    shelf: Shelf<Notes<E>, Signed, People>,
    secret: Secret,
}

impl<const E: bool> Deref for Notebook<E> {
    type Target = Shelf<Notes<E>, Signed, People>;
    fn deref(&self) -> &Self::Target {
        &self.shelf
    }
}

impl<const E: bool> DerefMut for Notebook<E> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.shelf
    }
}

type Here = Notebook<false>;

const LIMIT: usize = 64 << 10;

fn secret(of: char) -> Secret {
    Secret::new(&of.to_string().repeat(64)).expect("a seed")
}

fn begun() -> Genesis {
    mk_genesis("notes", &"0".repeat(32)).expect("a genesis")
}

fn root() -> PublicKey {
    secret('a').public()
}

fn key(of: char) -> Holder {
    person(&secret(of).public())
}

/// Counts the shelves, because each shelf of a test is a run of its own.
static RUN: AtomicU64 = AtomicU64::new(0);

/// The holder of `me`. The root gave Ada the key `b` and Bo the key `c`. Everybody else says that they are Ada.
fn writer(me: char) -> Writer<Keys> {
    let actor = if me == 'c' { "bo" } else { "ada" };
    let run = RUN.fetch_add(1, Ordering::Relaxed);
    Writer {
        run: format!("{run:064x}").parse().expect("a name"),
        actor: Actor::new(actor).expect("an actor"),
        key: Keys {
            key: secret(me).public(),
            root: root(),
            roots: BTreeSet::new(),
        },
        epoch: 0,
    }
}

/// The writer of a program that has the secret `me` itself.
fn with_secret(me: char, actor: &str) -> Writer<Keys<Secret>> {
    let Writer { run, key, .. } = writer(me);
    Writer {
        run,
        actor: Actor::new(actor).expect("an actor"),
        key: Keys {
            key: secret(me),
            root: key.root,
            roots: key.roots,
        },
        epoch: 0,
    }
}

/// The shelf of the holder of `me`, who believes the reports of `them`.
fn cut(me: char, them: &[char], letter: usize) -> Here {
    let keys = [("ada", 'b'), ("bo", 'c')]
        .map(|(actor, of)| (Actor::new(actor).expect("an actor"), secret(of).public()));
    let first = signed_by(&secret('a'), added(&begun(), &keys));
    let others = them.iter().map(|them| secret(*them).public());
    let shelf = Shelf::among(
        &Notes::<false>::vocabulary(),
        writer(me),
        begun(),
        first,
        others,
        letter,
    );
    let secret = secret(me);
    Notebook { shelf, secret }
}

fn shelf(me: char, them: &[char]) -> Here {
    cut(me, them, LIMIT)
}

/// A note that the device has not signed yet.
fn unsigned(shelf: &mut Here, place: &str, words: &str) -> Hash {
    let heads = shelf.heads().expect("heads");
    let ObjectKey(name) = shelf
        .seal(
            &(place.to_owned(), words.to_owned()),
            0,
            Over::Screen(&heads),
        )
        .expect("sealed");
    Hash::new(name.as_str()).expect("a name")
}

fn note(shelf: &mut Here, place: &str, words: &str) -> Hash {
    let name = unsigned(shelf, place, words);
    signs(shelf);
    name
}

/// The device signs what the shelf asks it to.
fn signs(shelf: &mut Here) {
    let Notebook { shelf, secret } = shelf;
    shelf.sign(secret).expect("signs");
}

fn names(shelf: &Here) -> Vec<Hash> {
    let writes = shelf.read().by(&root()).expect("read");
    writes.iter().map(|write| write.name).collect()
}

fn latest(shelf: &Here) -> BTreeSet<Hash> {
    let writes = shelf.read().latest(&root()).expect("read");
    writes.iter().map(|write| write.name).collect()
}

fn standings(shelf: &Here) -> BTreeMap<ObjectKey, Standing> {
    let own = shelf.own().expect("read");
    own.into_iter().map(|own| (own.key, own.standing)).collect()
}

/// Who has said that they have the person's own write `name`.
fn with(shelf: &Here, name: Hash) -> BTreeSet<Holder> {
    let standing = standings(shelf).remove(&ObjectKey(name.to_hex()));
    let Standing { device, others } = standing.expect("the write is the person's own");
    let others = others.into_iter().filter(|(_, said)| *said == Said::Has);
    let device = (device == Kept::Has).then_some(Holder::Device);
    others
        .map(|(key, _)| Holder::Other(key))
        .chain(device)
        .collect()
}

/// What the shelf now says to `holder`.
fn says<const E: bool>(shelf: &Notebook<E>, holder: &Holder) -> Vec<Thing> {
    let letters = shelf.letters().expect("read").remove(holder);
    let letters = letters.into_iter().flatten();
    let thing = |given| match given {
        Given::Root(root) => Some(root.thing),
        Given::Unsigned(unsigned) => Some(signed(&unsigned, &shelf.secret).expect("signs")),
        Given::Replace { .. } => None,
    };
    letters.filter_map(thing).collect()
}

/// The line to `holder` takes what the shelf says to it.
fn posts(shelf: &mut Here, holder: &Holder) -> Vec<Thing> {
    let things = says(shelf, holder);
    let took = things.clone();
    let took = Line::Took { things: took };
    shelf.join(holder, &took).expect("joins");
    things
}

fn hears(shelf: &mut Here, from: &Holder, things: Vec<Thing>) {
    shelf.join(from, &Line::Heard { things }).expect("joins");
}

fn opens(shelf: &mut Here, holder: &Holder, things: Vec<Thing>) {
    shelf.join(holder, &Line::Opened { things }).expect("joins");
}

fn meets<const E: bool>(one: &mut Here, other: &mut Notebook<E>) -> usize {
    let went = meet(
        (&mut one.shelf, &one.secret),
        (&mut other.shelf, &other.secret),
    );
    went.expect("they talk")
}

fn talk<const E: bool>(one: &mut Here, other: &mut Notebook<E>) -> usize {
    let went = meets(one, other);
    assert!(went < 20, "{went} letters");
    went
}

/// Each letter here has room for a few notes, and bo has no key of ada's yet. What a letter brought is read before the
/// next one goes.
#[test]
fn what_a_letter_brought_can_be_read_before_the_next() {
    let mut ada = cut('b', &['c'], 3 << 10);
    let them = [secret('b').public()];
    let shelf = Shelf::among(
        &Notes::<false>::vocabulary(),
        writer('c'),
        begun(),
        [],
        them,
        LIMIT,
    );
    let secret = secret('c');
    let mut bo: Here = Notebook { shelf, secret };
    for n in 0..60 {
        note(&mut ada, &format!("place {n}"), &"x".repeat(600));
    }
    while names(&bo).len() < 60 {
        let before = bo.read().dag().objects().len();
        hears(&mut bo, &key('b'), posts(&mut ada, &key('c')));
        let objects = bo.read().dag().objects();
        assert!(objects.len() > before, "nothing after {before}");
        let notes = objects.values().filter(|object| object.event().is_some());
        assert_eq!(names(&bo).len(), notes.count());
    }
}

/// Ada and Bo had the history from Cy and never from each other, and it is longer than a letter.
#[test]
fn two_that_share_a_long_history_through_a_third_get_everything() {
    let small = 2 << 10;
    let (mut ada, mut bo, mut cy) = (
        cut('b', &['c', 'd'], small),
        cut('c', &['b', 'd'], small),
        shelf('d', &['b', 'c']),
    );
    for n in 0..40 {
        note(&mut ada, "door", &n.to_string());
    }
    meets(&mut ada, &mut cy);
    meets(&mut bo, &mut cy);
    for n in 0..40 {
        note(&mut ada, "gate", &n.to_string());
        note(&mut bo, "roof", &n.to_string());
    }
    meets(&mut ada, &mut bo);
    assert_eq!(latest(&ada).len(), 3);
    assert_eq!(latest(&ada), latest(&bo));
}

#[test]
fn a_write_is_with_whoever_has_said_that_they_have_it() {
    let (mut ada, mut bo) = (shelf('b', &['c']), shelf('c', &['b']));
    let name = note(&mut ada, "door", "closed");
    assert_eq!(with(&ada, name), BTreeSet::new());

    let letters = posts(&mut ada, &key('c'));
    assert_eq!(says(&ada, &key('c')), [], "it goes once");
    assert_eq!(with(&ada, name), BTreeSet::new(), "sent is not had");
    hears(&mut bo, &key('b'), letters);
    let letters = posts(&mut bo, &key('b'));
    hears(&mut ada, &key('c'), letters);
    assert_eq!(with(&ada, name), [key('c')].into());
    assert_eq!(names(&bo), [name]);

    posts(&mut ada, &Holder::Device);
    assert_eq!(with(&ada, name), [Holder::Device, key('c')].into());

    // Bo starts again with nothing: what he has reported once stays reported, and he is given the store again.
    let mut again = shelf('c', &['b']);
    talk(&mut again, &mut ada);
    assert_eq!(with(&ada, name), [Holder::Device, key('c')].into());
    assert_eq!(names(&again), [name]);
}

/// A write counts for its writer before the device has signed it, and nobody else hears of it. What was written over
/// it waits with it.
#[test]
fn a_write_goes_to_nobody_before_it_is_signed() {
    let (mut ada, mut bo) = (shelf('b', &['c']), shelf('c', &['b']));
    let first = note(&mut ada, "door", "open");
    let second = unsigned(&mut ada, "door", "closed");
    assert_eq!(latest(&ada), [second].into());
    for _ in 0..3 {
        let letters = posts(&mut ada, &key('c'));
        let named = |thing: &Thing| {
            let text = thing.text().expect("a text");
            text.contains(&second.to_hex()) || text.contains("closed")
        };
        assert!(!letters.iter().any(named), "{letters:?}");
        hears(&mut bo, &key('b'), letters);
        let letters = posts(&mut bo, &key('b'));
        hears(&mut ada, &key('c'), letters);
    }
    assert_eq!(names(&bo), [first]);

    signs(&mut ada);
    signs(&mut ada);
    talk(&mut ada, &mut bo);
    assert_eq!(latest(&bo), [second].into());
}

/// The device stopped after it kept a write and before it signed it. The page that opens again asks for the signature.
#[test]
fn a_write_that_was_kept_without_its_signature_is_signed_later() {
    let mut ada = shelf('b', &['c']);
    let name = unsigned(&mut ada, "door", "closed");
    let change = ada.read().dag().print(&name).expect("held");
    let mut again = shelf('b', &['c']);
    opens(&mut again, &Holder::Device, vec![change.into()]);
    assert_eq!(with(&again, name), [Holder::Device].into());
    signs(&mut again);
    let mut bo = shelf('c', &['b']);
    talk(&mut again, &mut bo);
    assert_eq!(names(&bo), [name]);
}

/// Ada trusts her own key. The page closed after the device kept her first write and before the device signed it. The
/// next page has the write, and has it still when the device has signed what that page asks for.
#[test]
fn a_first_write_stays_after_a_crash() {
    let own = secret('b').public();
    let open = |device: &Device| -> Shelf<Notes<false>, Signed, Server> {
        let mut writer = writer('b');
        writer.key.root = own.clone();
        let vocabulary = Notes::<false>::vocabulary();
        let begun = genesis_named("notes").expect("begins");
        Shelf::kept(&vocabulary, writer, &begun, device).expect("opens")
    };
    let count = |page: &Shelf<_, Signed, Server>| page.read().by(&own).expect("read").len();
    let mut first = open(&Device::Barred);
    let write = ("door".to_owned(), "closed".to_owned());
    let heads = first.heads().expect("heads");
    first.seal(&write, 0, Over::Screen(&heads)).expect("sealed");
    let things = prints(first.read().dag())
        .into_iter()
        .map(Thing::from)
        .collect();
    let mut again = open(&Device::Clearable { things });
    assert_eq!(count(&again), 1);
    again.sign(&secret('b')).expect("signs");
    assert_eq!(count(&again), 1);
}

/// Somebody sends a write that says it is Ada's and that nobody signed. Ada's device is not asked to sign it.
#[test]
fn a_write_that_nobody_signed_is_not_taken_from_another_holder() {
    let mut eve = shelf('b', &['c']);
    let name = unsigned(&mut eve, "door", "open");
    let change = eve.read().dag().print(&name).expect("held");
    let change = String::from_utf8(change).expect("a text");
    let mut bo = shelf('c', &['b']);
    let greeting = posts(&mut bo, &key('b'));
    let greeting = greeting[0].text().expect("a text");
    let mut letter = Letter::<SignedReport>::parse(greeting).expect("a letter");
    letter.prints = vec![change];
    let mut ada = shelf('b', &['c']);
    hears(&mut ada, &key('c'), vec![letter.print().into()]);
    assert_eq!(names(&ada), []);
    let given = ada.letters().expect("read").remove(&Holder::Device);
    let asks = |given: &Given| matches!(given, Given::Unsigned(_));
    assert!(!given.into_iter().flatten().any(|given| asks(&given)));
}

/// Ada trusts her own key and nobody else's. Somebody else has said already, in the same words, that the key is hers.
#[test]
fn a_writer_says_whose_their_key_is_though_somebody_else_said_it() {
    let ada = Actor::new("ada").expect("an actor");
    let says = signed_by(
        &secret('d'),
        added(&begun(), &[(ada, secret('b').public())]),
    );
    let mut ada = writer('b');
    ada.key.root = secret('b').public();
    let vocabulary = Notes::<false>::vocabulary();
    let shelf = Shelf::among(&vocabulary, ada, begun(), says, [], LIMIT);
    let secret = secret('b');
    let own = secret.public();
    let mut ada: Here = Notebook { shelf, secret };
    let name = note(&mut ada, "door", "closed");
    let proven = |here: &Here| -> Vec<Hash> {
        let writes = here.read().by(&own).expect("read");
        writes.iter().map(|write| write.name).collect()
    };
    assert_eq!(proven(&ada), [name]);
    let device = posts(&mut ada, &Holder::Device);
    let texts = device.iter().map(Thing::bytes);
    let dag: Dag<Declared> = Dag::from_texts(&vocabulary, texts);
    let policy = Proven::new(Untrusted::none(), [own], &dag);
    assert_eq!(dag.verify(&policy), []);
}

/// A letter is taken by the line and never arrives. The write after it goes alone, and when the line of either side
/// opens again, the lost one goes too.
#[test]
fn a_write_that_was_lost_goes_when_either_side_connects_again() {
    for from_ada in [true, false] {
        let (mut ada, mut bo) = (shelf('b', &['c']), shelf('c', &['b']));
        talk(&mut ada, &mut bo);
        note(&mut ada, "door", "red");
        posts(&mut ada, &key('c'));
        note(&mut ada, "roof", "blue");
        let [second] = &posts(&mut ada, &key('c'))[..] else {
            panic!("one letter")
        };
        let second = second.text().expect("a text");
        let second = Letter::<SignedReport>::parse(second).expect("a letter");
        assert_eq!(second.prints.len(), 2, "the change and its signature");

        if from_ada {
            opens(&mut ada, &key('c'), Vec::new());
        } else {
            opens(&mut bo, &key('b'), Vec::new());
        }
        for _ in 0..3 {
            let letters = posts(&mut ada, &key('c'));
            hears(&mut bo, &key('b'), letters);
            let letters = posts(&mut bo, &key('b'));
            hears(&mut ada, &key('c'), letters);
        }
        assert_eq!(latest(&bo), latest(&ada), "from ada: {from_ada}");
        assert_eq!(latest(&bo).len(), 2);
    }
}

/// A phone and a laptop of one person wrote about one row while neither saw the other. Once they have met, the later
/// write is the last on both, whatever the names of the objects say.
#[test]
fn own_writes_made_apart_are_in_the_order_of_their_instants() {
    for later in 1..8 {
        let write = |at: u64, words: &str| {
            let mut one = shelf('b', &['c']);
            let heads = one.heads().expect("heads");
            one.seal(
                &("door".to_owned(), words.to_owned()),
                at,
                Over::Screen(&heads),
            )
            .expect("sealed");
            one
        };
        let (mut phone, mut laptop) = (write(later, "closed"), write(0, "open"));
        let (from_phone, from_laptop) = (
            says(&phone, &Holder::Device),
            says(&laptop, &Holder::Device),
        );
        hears(&mut phone, &Holder::Device, from_laptop);
        hears(&mut laptop, &Holder::Device, from_phone);
        for here in [phone, laptop] {
            let own = here.own().expect("read").into_iter();
            let words: Vec<String> = own.map(|own| own.event.1).collect();
            assert_eq!(words, ["open", "closed"], "{later} ms apart");
        }
    }
}

/// A page loaded before an update cannot read a letter of this build. What it was writing is on its device, and goes
/// once the page is loaded again.
#[test]
fn a_write_the_device_keeps_goes_after_the_page_is_loaded_again() {
    let (mut ada, mut bo) = (shelf('b', &['c']), shelf('c', &['b']));
    let name = note(&mut ada, "door", "closed");
    let device = posts(&mut ada, &Holder::Device);

    let greeting = &says(&ada, &key('c'))[0];
    let new = greeting.text().expect("a text");
    let old = new.replace("Begin(", "Report(");
    assert_ne!(old, new);
    Letter::<SignedReport>::parse(&old).expect_err("the word is gone");

    let mut again = shelf('b', &['c']);
    opens(&mut again, &Holder::Device, device);
    assert_eq!(with(&again, name), [Holder::Device].into());
    talk(&mut again, &mut bo);
    assert_eq!(names(&bo), [name]);
}

#[test]
fn two_programs_that_share_nothing_end_each_exchange() {
    let elsewhere = mk_genesis("elsewhere", &"1".repeat(32)).expect("a genesis");
    let them = [secret('b').public()];
    let eve = Shelf::among(
        &Notes::<true>::vocabulary(),
        writer('d'),
        elsewhere,
        [],
        them,
        LIMIT,
    );
    let mut eve = Notebook::<true> {
        shelf: eve,
        secret: secret('d'),
    };
    let mut ada = shelf('b', &['d']);
    note(&mut ada, "door", "closed");
    for _ in 0..3 {
        assert!(talk(&mut ada, &mut eve) <= 6);
        assert_eq!(says(&ada, &key('d')), []);
        assert_eq!(says(&eve, &key('b')), []);
    }
}

#[test]
fn a_stranger_is_answered_and_not_believed() {
    let (mut ada, mut bo) = (shelf('b', &[]), shelf('c', &['b']));
    let name = note(&mut ada, "door", "closed");
    talk(&mut bo, &mut ada);
    assert_eq!(names(&bo), [name]);
    assert_eq!(with(&ada, name), BTreeSet::new());
}

/// Bo does not know Ada, and forgets her when his line opens again. Her next letter brings what was lost, too.
#[test]
fn a_write_to_a_stranger_that_was_lost_goes_with_the_next() {
    let (mut ada, mut bo) = (shelf('b', &['c']), shelf('c', &[]));
    talk(&mut ada, &mut bo);
    note(&mut ada, "door", "red");
    posts(&mut ada, &key('c'));
    opens(&mut bo, &key('b'), Vec::new());
    note(&mut ada, "roof", "blue");
    for _ in 0..3 {
        let letters = posts(&mut ada, &key('c'));
        hears(&mut bo, &key('b'), letters);
        let letters = posts(&mut bo, &key('b'));
        hears(&mut ada, &key('c'), letters);
    }
    assert_eq!(latest(&bo), latest(&ada));
    assert_eq!(latest(&bo).len(), 2);
    assert_eq!(says(&ada, &key('c')), []);
    assert_eq!(says(&bo, &key('b')), []);
}

/// Someone who does not have a key that the root gave can write, and nobody reads it.
#[test]
fn a_write_that_the_root_does_not_prove_is_not_read() {
    let (mut eve, mut bo) = (shelf('d', &['c']), shelf('c', &['d']));
    let kept = note(&mut bo, "door", "closed");
    talk(&mut bo, &mut eve);
    note(&mut eve, "door", "open");
    talk(&mut eve, &mut bo);
    assert_eq!(
        bo.read().dag().objects().len(),
        eve.read().dag().objects().len()
    );
    assert_eq!(names(&bo), [kept]);
    assert_eq!(latest(&bo), [kept].into());
}

#[test]
fn a_report_does_not_grow_with_the_store() {
    let (mut ada, mut bo) = (shelf('b', &['c']), shelf('c', &['b']));
    for at in 0..60 {
        note(&mut ada, "door", &(2 * at).to_string());
        note(&mut bo, "door", &(2 * at + 1).to_string());
        if at % 5 == 0 {
            talk(&mut ada, &mut bo);
        }
        let tips = ada.read().dag().tips().len();
        assert!(tips < 80, "{tips} tips");
    }
    let policy = Proven::new(Untrusted::none(), [root()], ada.read().dag());
    assert_eq!(ada.read().dag().verify(&policy), []);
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
                    let name = note(&mut both[who], place, &at.to_string());
                    replaced.extend(seen[who].insert(place, [name].into()).unwrap_or_default());
                }
                Step::Join => {
                    let [ada, bo] = &mut both;
                    talk(ada, bo);
                    let [ada, bo] = &mut seen;
                    for (place, names) in bo.iter() {
                        ada.entry(place).or_default().extend(names);
                    }
                    for names in ada.values_mut() {
                        names.retain(|name| !replaced.contains(name));
                    }
                    bo.clone_from(ada);
                    prop_assert_eq!(both[0].read().dag(), both[1].read().dag());
                }
            }
            for (shelf, seen) in both.iter().zip(&seen) {
                let now: BTreeSet<Hash> = seen.values().flatten().copied().collect();
                prop_assert_eq!(latest(shelf), now);
            }
        }
        for shelf in &both {
            prop_assert_eq!(shelf.read().dag().verify(&Proven::new(Untrusted::none(), [root()], shelf.read().dag())), []);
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
                    note(&mut both[who], place, &at.to_string());
                }
                Step::Join => {
                    let [ada, bo] = &mut both;
                    talk(ada, bo);
                }
            }
            let things = posts(&mut both[0], &Holder::Device);
            prop_assert_eq!(says(&both[0], &Holder::Device), []);
            for thing in things {
                prop_assert!(device.insert(thing), "a thing is kept once");
            }
        }
        let things: Vec<Thing> = device.into_iter().collect();
        let (one, two) = things.split_at(cut.min(things.len()));
        let mut again = shelf('b', &['c']);
        opens(&mut again, &Holder::Device, two.to_vec());
        opens(&mut again, &Holder::Device, one.to_vec());
        prop_assert_eq!(again.read().dag(), both[0].read().dag());
        prop_assert_eq!(standings(&again), standings(&both[0]));
        prop_assert!(things.is_empty() || says(&again, &Holder::Device).is_empty());
    }
}

/// Another tab of Ada's shows what she wrote as hers, and what Bo wrote as a reading.
#[test]
fn what_the_device_is_to_keep_says_whose_it_is() {
    let (mut ada, mut bo) = (shelf('b', &['c']), shelf('c', &['b']));
    note(&mut ada, "door", "open");
    note(&mut bo, "gate", "shut");
    talk(&mut ada, &mut bo);
    let own = |shelf: &Here| -> Vec<Thing> {
        let given = shelf.letters().expect("read").remove(&Holder::Device);
        let own = given.into_iter().flatten().filter_map(|given| match given {
            Given::Root(root) if root.whose == Whose::Person => Some(root.thing),
            Given::Root(_) | Given::Unsigned(_) | Given::Replace { .. } => None,
        });
        own.collect()
    };
    let (ada, bo) = (own(&ada), own(&bo));
    // A write and its signature.
    assert_eq!((ada.len(), bo.len()), (2, 2));
    for (own, words) in [(&ada, "open"), (&bo, "shut")] {
        let says = |thing: &Thing| thing.text().is_ok_and(|text| text.contains(words));
        assert!(own.iter().any(says), "{own:?}");
    }
}

/// One step of a run of the program that holds `ada`.
#[derive(Debug, Clone)]
enum Arrival {
    Write(usize, &'static str),
    /// The line of Ada, Bo or Eve opens. Eve's key is one that the root did not give.
    Open(usize),
    /// The line of one of them takes what it has to say, and it is on its way.
    Post(usize),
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
    let step = prop_oneof![
        4 => (0..3_usize, place).prop_map(|(who, at)| Arrival::Write(who, at)),
        1 => (0..3_usize).prop_map(Arrival::Open),
        4 => (0..3_usize).prop_map(Arrival::Post),
        4 => any::<prop::sample::Index>().prop_map(Arrival::Deliver),
        2 => any::<prop::sample::Index>().prop_map(Arrival::Hand),
        2 => Just(Arrival::Keep),
        1 => Just(Arrival::Revoke),
        1 => Just(Arrival::Junk),
    ];
    vec(step, 0..30)
}

/// What the root proves, as the last words at each place.
fn read(shelf: &Notebook<false>) -> Result<BTreeMap<String, String>, String> {
    let writes = shelf.read().by(&root()).map_err(|e| e.to_string())?;
    let notes = writes
        .iter()
        .filter_map(|write| Notes::<false>::event(write.event));
    Ok(notes.collect())
}

/// A value moves on over a write that is proven, or that the person has still to sign. It is asked for again where a key was
/// taken back, and where the device gave a write of somebody else whose signature has not come.
#[test]
fn a_value_moves_on_over_what_is_proven() {
    let moves = |was: &Here, now: &Here| {
        moves_on::<_, Notes<false>>(&was.shelf, &now.shelf, |shelf| {
            read(&Notebook {
                shelf: shelf.clone(),
                secret: secret('b'),
            })
        })
        .expect("the law")
    };
    let (mut ada, mut bo) = (shelf('b', &['c']), shelf('c', &['b']));
    meets(&mut ada, &mut bo);
    let was = ada.clone();
    note(&mut bo, "door", "open");
    meets(&mut ada, &mut bo);
    let open = BTreeMap::from([("door".to_owned(), "open".to_owned())]);
    assert_eq!(moves(&was, &ada), Some(open));

    let was = ada.clone();
    unsigned(&mut ada, "gate", "shut");
    assert!(moves(&was, &ada).is_some());

    let was = ada.clone();
    let name = unsigned(&mut bo, "gate", "open");
    let write = bo.read().dag().print(&name).expect("held").into();
    hears(&mut ada, &Holder::Device, vec![write]);
    assert_ne!(was.heads(), ada.heads());
    assert_eq!(moves(&was, &ada), None);

    let was = ada.clone();
    let taken = revoked(&ada).to_vec();
    hears(&mut ada, &Holder::Device, taken);
    assert_eq!(moves(&was, &ada), None);
}

/// The revocation of Bo's key over what `shelf` has, and the root's signature of it.
fn revoked(shelf: &Here) -> [Thing; 2] {
    let genesis = seal_hash(&Envelope::<Declared>::Genesis(begun()));
    let tips = shelf.read().dag().tips().into_iter().collect();
    let actor = Actor::new("bo").expect("an actor");
    let revoked = mk_key_revoked(genesis, tips, actor, secret('c').public()).expect("tips");
    let revoked = Envelope::KeyRevoked(revoked);
    let signed = Envelope::Signed(secret('a').sign(&seal_hash(&revoked)));
    let mut held = shelf.read().dag().clone();
    let both = [revoked, signed].map(|object| (seal_hash(&object), object));
    held.grow(both.clone().into());
    both.map(|(name, _)| held.print(&name).expect("held").into())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(8))]

    /// A shelf keeps its proofs and grows them. After each arrival it reads the same as one that is made at once from
    /// everything it has, so the kept proofs are those of what it holds and of what each holder has. What a holder has
    /// said of a write never shrinks. When the lines open again, whatever was lost arrives.
    #[test]
    fn a_shelf_reads_by_what_it_has_and_not_how_it_came(
        run in arrivals(),
        limit in prop::sample::select(vec![700, LIMIT]),
    ) {
        let keys = ['b', 'c', 'd'];
        let mut all = [('b', ['c']), ('c', ['b']), ('d', ['b'])]
            .map(|(me, them)| cut(me, &them, limit));
        // The letters on their way, each with who sent it and who it is for.
        let mut mail: Vec<(usize, usize, Thing)> = Vec::new();
        let mut device: Vec<Thing> = Vec::new();
        for (at, step) in run.into_iter().enumerate() {
            let before = standings(&all[0]);
            match step {
                Arrival::Write(who, place) => {
                    note(&mut all[who], place, &at.to_string());
                }
                Arrival::Open(who) => {
                    for them in keys {
                        opens(&mut all[who], &key(them), Vec::new());
                    }
                }
                Arrival::Post(who) => {
                    for (reader, them) in keys.into_iter().enumerate() {
                        let letters = posts(&mut all[who], &key(them));
                        mail.extend(letters.into_iter().map(|letter| (who, reader, letter)));
                    }
                }
                Arrival::Deliver(pick) => {
                    if !mail.is_empty() {
                        let (from, reader, letter) = mail[pick.index(mail.len())].clone();
                        hears(&mut all[reader], &key(keys[from]), vec![letter]);
                    }
                }
                Arrival::Hand(pick) => {
                    let things = says(&all[1], &Holder::Device);
                    let thing = things[pick.index(things.len())].clone();
                    hears(&mut all[0], &Holder::Device, vec![thing.clone()]);
                    device.push(thing);
                }
                Arrival::Keep => device.extend(posts(&mut all[0], &Holder::Device)),
                Arrival::Revoke => {
                    let things = revoked(&all[0]).to_vec();
                    hears(&mut all[0], &Holder::Device, things.clone());
                    device.extend(things);
                }
                Arrival::Junk => {
                    let junk = Thing::from(b"no object".to_vec());
                    hears(&mut all[0], &Holder::Device, vec![junk]);
                }
            }
            let ada = &all[0];
            let now = standings(ada);
            for (write, before) in &before {
                prop_assert!(before.device <= now[write].device);
                for (holder, said) in &before.others {
                    prop_assert!(*said <= now[write].others[holder]);
                }
            }
            let mut everything = device.clone();
            everything.extend(says(ada, &Holder::Device));
            let mut fresh = shelf('b', &['c']);
            opens(&mut fresh, &Holder::Device, everything);
            let mut on_device = shelf('b', &['c']);
            opens(&mut on_device, &Holder::Device, device.clone());
            prop_assert_eq!(names(ada), names(&fresh));
            prop_assert_eq!(latest(ada), latest(&fresh));
            let (fresh, on_device) = (standings(&fresh), standings(&on_device));
            for (write, standing) in now {
                prop_assert_eq!(&standing.others, &fresh[&write].others);
                let kept = on_device.get(&write).is_some_and(Standing::kept);
                prop_assert_eq!(standing.kept(), kept);
            }
        }
        let [ada, bo, _] = &mut all;
        meets(ada, bo);
        prop_assert_eq!(names(ada), names(bo));
        prop_assert!(standings(ada).values().all(Standing::arrived));
        prop_assert!(standings(bo).values().all(Standing::arrived));
    }

    /// The same answers in any order, and any of them twice, give each write the same standing.
    #[test]
    fn a_standing_does_not_know_the_order_of_the_answers(
        writes in 1..5_usize,
        order in vec(any::<prop::sample::Index>(), 0..24),
    ) {
        let mut ada = cut('b', &['c'], 700);
        let mut bo = shelf('c', &['b']);
        for n in 0..writes {
            note(&mut ada, "door", &n.to_string());
        }
        let mut asked = ada.clone();
        let mut answers = Vec::new();
        for thing in posts(&mut asked, &Holder::Device) {
            answers.push((Holder::Device, Line::Took { things: vec![thing] }));
        }
        loop {
            let letters = posts(&mut asked, &key('c'));
            if letters.is_empty() {
                break;
            }
            hears(&mut bo, &key('b'), letters);
            let things = posts(&mut bo, &key('b'));
            hears(&mut asked, &key('c'), things.clone());
            answers.push((key('c'), Line::Heard { things }));
        }
        let picked = order.iter().map(|pick| pick.index(answers.len()));
        let picked: Vec<usize> = picked.collect();
        let once: BTreeSet<usize> = picked.iter().copied().collect();
        let mut again = ada.clone();
        for (shelf, order) in [(&mut ada, picked), (&mut again, once.into_iter().collect())] {
            for at in order {
                let (from, answer) = &answers[at];
                shelf.join(from, answer).expect("joins");
            }
        }
        prop_assert_eq!(standings(&ada), standings(&again));
    }
}

/// Ada's device gives her Bo's write before its signature, and she speaks to Cy in between.
#[test]
fn a_write_that_waits_for_its_signature_reaches_others_with_it() {
    let (mut ada, mut bo) = (shelf('b', &['c', 'd']), shelf('c', &['b']));
    let mut cy = shelf('d', &['b']);
    let write = note(&mut bo, "door", "shut");
    let things = says(&bo, &Holder::Device);
    let is_write = |thing: &Thing| thing.name().to_hex() == write.to_hex();
    let (before, after): (Vec<_>, Vec<_>) = things.into_iter().partition(is_write);
    for things in [before, after] {
        hears(&mut ada, &Holder::Device, things);
        hears(&mut cy, &key('b'), posts(&mut ada, &key('d')));
    }
    assert_eq!(names(&ada), [write]);
    assert_eq!(names(&cy), [write]);
}

/// The form in which a device holds what another program reported. Devices hold it, so it does not change.
#[test]
fn a_report_is_kept_as_a_line_of_names() {
    let (mut ada, mut bo) = (shelf('b', &['c']), shelf('c', &['b']));
    posts(&mut ada, &Holder::Device);
    talk(&mut ada, &mut bo);
    let [report] = &says(&ada, &Holder::Device)[..] else {
        panic!("one report")
    };
    let line = report.text().expect("a text");
    let mut words = line.split(' ');
    assert_eq!(words.next(), Some("has"));
    assert_eq!(words.next(), Some(secret('c').public().as_str()));
    let tips: Vec<String> = ada
        .read()
        .dag()
        .tips()
        .into_iter()
        .map(Hash::to_hex)
        .collect();
    assert_eq!(words.collect::<Vec<_>>(), tips);
}

/// An office of the notes that the root itself runs. It has met Ada's key `b` and no other. Its judge writes down the
/// key behind each write, and says the same of all of them.
type Desk<'a> = Office<Notes<false>, Signed, Asked<'a>>;

struct Asked<'a>(&'a RefCell<BTreeMap<Hash, PublicKey>>, Verdict);

fn no() -> Verdict {
    let words = "no".to_owned();
    Verdict::Refuses { words }
}

impl Judges<Notes<false>, Signed> for Asked<'_> {
    fn judge(&mut self, case: &Case<'_, Notes<false>, Signed>) -> Result<Verdict, String> {
        self.0.borrow_mut().insert(case.name, case.by.clone());
        Ok(self.1.clone())
    }
}

fn desk<'a>(store: &str, asked: &'a RefCell<BTreeMap<Hash, PublicKey>>, says: Verdict) -> Desk<'a> {
    let office = Office::<Notes<false>, Signed>::open(
        &Notes::<false>::vocabulary(),
        with_secret('a', "desk"),
        store,
        [],
    );
    let mut office = office.expect("opens");
    office.admit(&Actor::new("ada").expect("an actor"), &secret('b').public());
    office.judging(Asked(asked, says))
}

/// A page of `me` that holds the first objects of the office's store and what the office has said by now.
fn page(me: char, office: &Desk<'_>) -> Shelf<Notes<false>, Signed, Server> {
    let mut page = Shelf::kept(
        &Notes::<false>::vocabulary(),
        writer(me),
        &genesis_named("notes").expect("begins"),
        &Device::Barred,
    )
    .expect("opens");
    let first = office
        .frame(&viewtree::replica::Needs::everything())
        .expect("answers");
    page.join(&server(), &Says::Server(first)).expect("joins");
    page
}

fn prints<E: Schema>(dag: &Dag<E>) -> Vec<String> {
    dag.objects()
        .keys()
        .map(|name| String::from_utf8(dag.print(name).expect("held")).expect("a text"))
        .collect()
}

fn wrote(page: &mut Shelf<Notes<false>, Signed, Server>, by: char, words: &str) -> Hash {
    let ObjectKey(name) = page
        .seal(
            &("door".to_owned(), words.to_owned()),
            0,
            Over::Screen(&page.heads().expect("heads")),
        )
        .expect("sealed");
    page.sign(&secret(by)).expect("signs");
    Hash::new(name.as_str()).expect("a name")
}

/// Ada's laptop `d` says that it is Ada, and nobody has admitted it.
#[test]
fn a_judge_is_told_the_key_that_speaks_for_the_writer_and_no_other() {
    let asked = RefCell::default();
    let mut office = desk("notes", &asked, no());
    let mut phone = page('b', &office);
    let one = wrote(&mut phone, 'b', "closed");
    let laptop = secret('d').sign(&one);
    let laptop = Envelope::<Declared>::Signed(laptop);
    let mut laptops = page('d', &office);
    let unknown = wrote(&mut laptops, 'd', "open");

    let mut sent = prints(phone.read().dag());
    sent.extend(prints(laptops.read().dag()));
    sent.push(canonical_envelope(&laptop));
    office.receive(&(), sent).expect("takes");
    let phone = secret('b').public();
    assert_eq!(*asked.borrow(), BTreeMap::from([(one, phone)]));
    assert_eq!(office.verdict(&unknown), None, "it can be admitted later");
}

/// Somebody said that their key is Ada's, and nobody signed it. A record or a device from before can hold that.
#[test]
fn nobody_signs_whose_a_key_is_when_they_find_it_among_what_was_kept() {
    let asked = RefCell::default();
    let mut office = desk("notes", &asked, Verdict::Takes);
    let mut eve = page('d', &office);
    let ada = Actor::new("ada").expect("an actor");
    let begun = eve
        .read()
        .dag()
        .held()
        .find_map(|(_, object)| match object {
            Envelope::Genesis(begun) => Some(begun.clone()),
            _ => None,
        });
    let said: Vec<Envelope<Declared>> =
        added(&begun.expect("begins"), &[(ada, secret('d').public())]);
    let said: Vec<String> = said.iter().map(canonical_envelope).collect();
    let mut record = office.record();
    record.prints.extend(said.clone());
    office.restore(&record).expect("reads");
    let write = wrote(&mut eve, 'd', "open");
    let sent = said.iter().cloned().chain(prints(eve.read().dag()));
    office.receive(&(), sent).expect("takes");
    assert_eq!(asked.take(), BTreeMap::new());
    assert_eq!(office.verdict(&write), None);

    let mut phone = page('b', &office);
    phone.sign(&secret('b')).expect("signs");
    let kept = said.into_iter().map(Thing::from).collect();
    phone
        .join(&Holder::Device, &Says::Device(Line::Heard { things: kept }))
        .expect("joins");
    let given = phone.letters().expect("read").remove(&Holder::Device);
    let given = match given {
        Some(Gives::Device(given)) => given,
        Some(Gives::Server(_)) | None => vec![],
    };
    let asks = |given: &Given| matches!(given, Given::Unsigned(_));
    assert!(!given.iter().any(asks));
}

/// The office took a write of Ada's, wrote over it, and lost both. It would refuse Ada's write now.
#[test]
fn an_office_has_its_own_writes_again_and_what_they_rest_on() {
    let asked = RefCell::default();
    let mut office = desk("notes", &asked, Verdict::Takes);
    let backup = office.record();
    let mut page = page('b', &office);
    let first = wrote(&mut page, 'b', "open");
    let sent = prints(page.read().dag());
    office.receive(&(), sent).expect("takes");
    let write = ("door".to_owned(), "closed".to_owned());
    let own = office.write(&write, 0).expect("writes");
    let answer = office
        .frame(&viewtree::replica::Needs::everything())
        .expect("answers");
    page.join(&server(), &Says::Server(answer)).expect("joins");
    asked.take();

    let mut again = desk("notes", &asked, no());
    again.restore(&backup).expect("reads");
    assert_eq!(again.verdict(&own), None);
    let sent = prints(page.read().dag());
    again.receive(&(), sent).expect("takes");
    for name in [first, own] {
        assert_eq!(again.verdict(&name), Some(Verdict::Takes));
    }
    assert_eq!(asked.take(), BTreeMap::new());

    // A page that opens with no server has that answer noted, and posts nothing. An office that comes back again gets
    // the writes from it all the same.
    let given = page.letters().expect("read").remove(&Holder::Device);
    let Some(Gives::Device(given)) = given else {
        panic!("the device is given what to keep");
    };
    let things = given.into_iter().filter_map(|given| match given {
        Given::Root(root) => Some(root.thing),
        Given::Unsigned(_) | Given::Replace { .. } => None,
    });
    let device = Device::Lasting {
        things: things.collect(),
    };
    let mut next = Shelf::<Notes<false>, Signed, Server>::kept(
        &Notes::<false>::vocabulary(),
        writer('b'),
        &genesis_named("notes").expect("begins"),
        &device,
    )
    .expect("opens");
    let letter = |page: &Shelf<Notes<false>, Signed, Server>| {
        let letter = page.letters().expect("read").remove(&server());
        let Some(Gives::Server(letter)) = letter else {
            panic!("a letter to the server");
        };
        letter
    };
    assert_eq!(letter(&next).0.prints, Vec::<String>::new());
    let mut again = desk("notes", &asked, no());
    again.restore(&backup).expect("reads");
    for _ in 0..2 {
        let sent = json!({ "letter": letter(&next), "needs": Needs::everything() });
        let sent = Sent::read(sent.to_string().as_bytes()).expect("reads");
        again.receive(&(), sent.prints().to_vec()).expect("takes");
        let answer = again.answer(&sent).expect("answers");
        next.join(&server(), &Says::Server(answer)).expect("joins");
    }
    for name in [first, own] {
        assert_eq!(again.verdict(&name), Some(Verdict::Takes));
    }
}

/// One key runs two stores. Neither takes what the other wrote, and its pages go on opening.
#[test]
fn an_office_takes_nothing_of_another_store() {
    let asked = RefCell::default();
    let mut other = desk("elsewhere", &asked, Verdict::Takes);
    let write = ("door".to_owned(), "closed".to_owned());
    other.write(&write, 0).expect("writes");

    let mut office = desk("notes", &asked, Verdict::Takes);
    let before = office.record();
    let unsigned = |record: Record| -> Vec<String> {
        let prints = record.prints.into_iter();
        prints
            .filter(|print| !print.starts_with("Signed("))
            .collect()
    };
    office
        .receive(&(), other.record().prints)
        .expect("goes through");
    assert_eq!(unsigned(office.record()), unsigned(before));
    let first = office
        .frame(&viewtree::replica::Needs::everything())
        .expect("answers");
    let opens = Shelf::<Notes<false>, Signed, Server>::open(
        &Notes::<false>::vocabulary(),
        writer('b'),
        &first,
        &Device::Barred,
    );
    assert_eq!(opens.err(), None);
}

/// The names of the changes that each of two pages and their office have after each step of `run`. In a step a page
/// writes, or the two pages and the office give each other everything.
fn changes<P: Proves>(
    run: &[Step],
    office: Writer<P::Secret>,
    pages: [Writer<P::Key>; 2],
    sign: fn(usize, &mut Shelf<Notes<false>, P, Server>),
    from: &P::Sender,
    first: Vec<String>,
) -> Vec<[BTreeSet<Hash>; 3]> {
    let vocabulary = Notes::<false>::vocabulary();
    let begins = genesis_named("notes").expect("begins");
    let mut pages = pages.map(|writer| {
        Shelf::<Notes<false>, P, Server>::kept(&vocabulary, writer, &begins, &Device::Barred)
            .expect("opens")
    });
    let mut office =
        Office::<Notes<false>, P>::open(&vocabulary, office, "notes", []).expect("opens");
    office.receive(from, first).expect("takes");
    let mut after = Vec::new();
    for (at, step) in run.iter().enumerate() {
        match step {
            Step::Write(who, place) => {
                let ms = u64::try_from(at).expect("a short run");
                let event = ((*place).to_owned(), at.to_string());
                pages[*who]
                    .seal(
                        &event,
                        ms,
                        Over::Screen(&pages[*who].heads().expect("heads")),
                    )
                    .expect("sealed");
                sign(*who, &mut pages[*who]);
            }
            Step::Join => {
                for page in &pages {
                    office
                        .receive(from, prints(page.read().dag()))
                        .expect("takes");
                }
                for page in &mut pages {
                    let told = Says::Server(
                        office
                            .frame(&viewtree::replica::Needs::everything())
                            .expect("answers"),
                    );
                    page.join(&server(), &told).expect("joins");
                }
            }
        }
        let names = |dag: &Dag<Declared>| {
            let changes = dag.objects().iter();
            changes
                .filter(|(_, object)| object.event().is_some())
                .map(|(name, _)| *name)
                .collect()
        };
        let [ada, bo] = &pages;
        let desk = Dag::from_texts(&vocabulary, office.record().prints);
        after.push([
            names(&desk),
            names(ada.read().dag()),
            names(bo.read().dag()),
        ]);
    }
    after
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(16))]

    /// A shelf whose objects are signed has the same changes as one that has no proofs, at each step. So who proves a
    /// write and what a shelf does with one are two choices, and neither is made for the other.
    #[test]
    fn a_shelf_without_its_proofs_has_the_same_changes(run in steps()) {
        let keys = [("ada", 'b'), ("bo", 'c')]
            .map(|(actor, of)| (Actor::new(actor).expect("an actor"), secret(of).public()));
        let first = signed_by::<Declared>(&secret('a'), added(&begun(), &keys));
        let first = first.iter().map(canonical_envelope).collect();
        let sign = |who: usize, page: &mut Shelf<Notes<false>, Signed, Server>| {
            page.sign(&secret(['b', 'c'][who])).expect("signs");
        };
        let desk = with_secret('a', "desk");
        let signed = changes(&run, desk, ['b', 'c'].map(writer), sign, &(), first);
        let session = |actor| Writer::session(writer('a').run, actor, 0).expect("an actor");
        let ada = Actor::new("ada").expect("an actor");
        let pages = ["ada", "bo"].map(session);
        let plain = changes::<Session>(&run, session("desk"), pages, |_, _| (), &ada, Vec::new());
        prop_assert_eq!(signed, plain);
    }
}

/// Another program keeps the store of notes: a hundred writes that it judged and did not sign, each made over nothing
/// but the genesis. The root signs them for that program's actor, and the office speaks for the store.
#[test]
fn an_office_speaks_for_a_history_that_was_made_elsewhere() {
    let vocabulary = Notes::<false>::vocabulary();
    let genesis = Envelope::<Declared>::Genesis(begun());
    let at = datetime_of(parse_iso("2026-01-02T03:04:05").expect("an instant")).expect("a time");
    let kept = (0..100).map(|n| {
        let noted = (format!("door {n}"), "open".to_owned());
        let print = Notes::<false>::print(&noted, at, "desk").expect("prints");
        let event = parse_event::<Declared>(&vocabulary, &print).expect("parses");
        let write = mk_change(seal_hash(&genesis), Vec::new(), event).expect("a write");
        Envelope::Change(write)
    });
    let desk = Actor::new("desk").expect("an actor");
    let whose = added(&begun(), &[(desk, root())]);
    let signed = signed_by(&secret('a'), whose.into_iter().chain(kept).collect());
    let record = Record {
        prints: signed.iter().map(canonical_envelope).collect(),
        refused: BTreeMap::new(),
    };
    let over = |record: &Record| {
        let writer = with_secret('a', "desk");
        let office = Office::<Notes<false>, Signed>::over(&vocabulary, writer, &begun(), record);
        let mut office = office.expect("reads");
        office.cover().expect("covers");
        office
    };
    let mut office = over(&record);
    // What `cover` added is in the record, so an office over that record adds nothing.
    let kept = office.record();
    assert!(kept.prints.len() > record.prints.len());
    assert_eq!(over(&kept).record().prints, kept.prints);

    let mut ada = writer('b');
    ada.key.root = ada.key.key.clone();
    ada.key.roots.insert(root());
    let mut page =
        Shelf::<Notes<false>, Signed, Server>::kept(&vocabulary, ada, &begun(), &Device::Barred)
            .expect("opens");
    let frame = office.frame(&Needs::everything()).expect("answers");
    page.join(&server(), &Says::Server(frame)).expect("joins");
    assert_eq!(page.read().by(&root()).expect("read").len(), 100);
    assert_eq!(page.heads().expect("heads")["store"].len(), 1);

    // The other program refuses a write of the page.
    let write = wrote(&mut page, 'b', "shut");
    office
        .restore(&Record {
            prints: Vec::new(),
            refused: BTreeMap::from([(write.to_hex(), "not today".to_owned())]),
        })
        .expect("reads");
    let letter = page.letters().expect("read").remove(&server());
    let Some(Gives::Server(letter)) = letter else {
        panic!("a letter to the server");
    };
    let sent = json!({ "letter": letter, "needs": Needs::everything() });
    let sent = Sent::read(sent.to_string().as_bytes()).expect("reads");
    let answer = office.answer(&sent).expect("answers");
    page.join(&server(), &Says::Server(answer)).expect("joins");
    let own = page.own().expect("read");
    let refused = Said::Refused {
        words: "not today".to_owned(),
    };
    assert_eq!(own[0].standing.others["server"], refused);
}
