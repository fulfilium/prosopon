//! A shelf and an office over the reference todo schema: a write is read at once, settles once it is under the store's heads, and
//! leaves the value once the store refuses it. A value the store of record computed reads at the heads it names, with
//! the person's writes those heads do not cover applied over it.

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};

use prodrome::composed::{self, Composed};
use prodrome::event::{Actor, EventKind, Hash, TodoEvent, canonical, mk_created};
use prodrome::exchange::{Letter, Place, Report};
use prodrome::literal::Datetime;
use prodrome::reference::Todo;
use prodrome::schema::Schema;
use prodrome::schema::both::Both;
use prodrome::schema::side::Side;

use proptest::collection::vec;
use proptest::prelude::*;
use prosopon::{Device, Given, Line, Thing};
use prosopon_store::objects::History;
use prosopon_store::office::{Asks, Office, Record};
use prosopon_store::proof::{Session, Writer};
use prosopon_store::run::Run;
use prosopon_store::server::{
    self, Gives, Posted, SERVER, Says, Server, Stored, Value, genesis_named, opening_named,
};
use prosopon_store::shelf::{CameIn, Folded, Recorded, Shelf};
use viewtree::replica::{
    Answers, Computed, Computes, End, Holds, Needs, Over, Reading, Store as _, Writes,
};
use viewtree::state::{Holder, ObjectKey, Part, Said, Standing, Wait, Writers};

type Kind = Composed<Todo>;
type Page = Shelf<Titles, Session, Server>;

/// The titles of the todos made.
struct Titles;

impl Part for Titles {
    type Value = BTreeSet<String>;
    type Event = String;
    type Key = String;
    const WRITERS: Writers = Writers::Commute;
    fn apply(value: &mut Self::Value, event: &String) {
        value.insert(event.clone());
    }
    fn key(event: &String) -> String {
        event.clone()
    }
}

fn vocabulary() -> <Kind as Schema>::Vocabulary {
    composed::vocabulary::<Todo>().expect("admits")
}

impl Recorded for Titles {
    type Kind = Kind;
    fn print(event: &String, at: Datetime, actor: &str) -> Result<String, String> {
        let made = mk_created::<Todo>(event, at, actor, event, "").map_err(|e| e.to_string())?;
        Ok(canonical(
            &Both::<_, prodrome::definitions::Definitions>::of(Side::Left(made)),
        ))
    }
    fn event(recorded: &Kind) -> Option<String> {
        match recorded.side() {
            Side::Left(TodoEvent {
                kind: EventKind::Created { text, .. },
                ..
            }) => Some(text.clone()),
            Side::Left(_) | Side::Right(_) => None,
        }
    }
}

impl Folded<Titles> for Titles {
    fn read(history: &History<'_, Kind, Session>) -> Result<BTreeSet<String>, String> {
        Ok(history.events()?.filter_map(Self::event).collect())
    }
}

fn reading(shelf: &Page, computes: &Computes<Page, Titles>) -> Reading<Titles> {
    computes
        .read(shelf, &Writes::of(shelf).expect("the shelf reads"))
        .expect("the shelf reads")
}

fn ada() -> Actor {
    writer(0, "ada", 0).actor
}

fn writer(run: u8, actor: &str, epoch: u64) -> Writer<()> {
    Writer::session(Run::from([run; 32]), actor, epoch).expect("an actor")
}

fn opened() -> Page {
    opened_as("ada")
}

/// A page of `actor`.
fn opened_as(actor: &str) -> Page {
    Shelf::open(
        &vocabulary(),
        writer(1, actor, 0),
        &opening_named::<Titles>("example.test").expect("a genesis with a plain name prints"),
        &Device::Barred,
    )
    .expect("the genesis reads")
}

/// A write comes in with the one that it rests on, and is left without it.
#[test]
fn a_write_that_rests_on_a_missing_one_does_not_come_in() {
    let mut page = opened();
    let mut writes = |title: &str| {
        page.seal(
            &title.to_owned(),
            5,
            Over::Screen(&page.heads().expect("heads")),
        )
        .expect("seals");
        letter(&page).0.prints
    };
    let first = writes("bread");
    let both = writes("bread");
    let second: Vec<String> = both
        .iter()
        .filter(|text| !first.contains(text))
        .cloned()
        .collect();
    let comes_in = |prints: &[String]| {
        let record = Record {
            prints: prints.to_vec(),
            refused: BTreeMap::new(),
        };
        opened().comes_in(&record).expect("a record that reads")
    };
    assert!(matches!(comes_in(&both), CameIn::All(_)));
    let CameIn::Part { left, .. } = comes_in(&second) else {
        panic!("a write came in without the one it rests on");
    };
    assert_eq!(left, second.into_iter().collect());
}

/// The server's letter is written where it is read, not at each change: what a page takes in many steps makes one
/// letter. A change after which it says the same keeps its place.
#[test]
fn what_comes_in_many_steps_makes_one_letter() {
    let mut elsewhere = opened_as("bo");
    for title in ["bread", "milk", "tea", "salt"] {
        let saw = elsewhere.heads().expect("heads");
        let sealed = elsewhere.seal(&title.to_owned(), 5, Over::Screen(&saw));
        sealed.expect("seals");
    }
    let mut page = opened();
    let place = |page: &Page| letter(page).0.report.place().at;
    let first = place(&page);
    let hears = |page: &mut Page, things| {
        let line = Says::Device(Line::Heard { things });
        page.join(&Holder::Device, &line).expect("joins");
    };
    for thing in kept(&elsewhere) {
        hears(&mut page, vec![thing]);
    }
    assert_eq!(place(&page), first + 1);
    hears(&mut page, Vec::new());
    assert_eq!(place(&page), first + 1);
}

/// A letter without its place: what it says.
fn says(mut posted: Posted) -> Posted {
    let (Report::Begin { place, .. } | Report::Answer { place, .. }) = &mut posted.0.report;
    place.at = 0;
    posted
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]

    /// When a letter is read is not seen in what it says. A page that reads its letter at some steps reads what a page
    /// that reads it at every step reads there, and between two of its own reads the place is later exactly if the letter
    /// says something else.
    #[test]
    fn a_letter_says_the_same_whenever_it_is_read(
        steps in vec((0..5usize, prop_oneof!["bread", "eggs", "tea"], any::<bool>()), 1..12),
    ) {
        let mut elsewhere = opened_as("bo");
        for title in ["milk", "salt", "rice"] {
            let saw = elsewhere.heads().expect("heads");
            elsewhere.seal(&title.to_owned(), 5, Over::Screen(&saw)).expect("seals");
        }
        let things = kept(&elsewhere);
        let (mut often, mut seldom) = (opened(), opened());
        let mut offices = [office(), office()];
        let mut last = letter(&seldom);
        for (at, (kind, title, read)) in steps.iter().enumerate() {
            // Reading what the device is to keep reads the server's letter too, so only the often read page is asked.
            let acknowledged = if *kind == 4 { kept(&often) } else { Vec::new() };
            // A page that posts its letter reads it.
            let read = *read || *kind == 3;
            let posted = (*kind == 3).then(|| letter(&seldom));
            for (page, office) in [&mut often, &mut seldom].into_iter().zip(&mut offices) {
                match kind {
                    0 => {
                        let saw = page.heads().expect("heads");
                        page.seal(title, 5, Over::Screen(&saw)).expect("seals");
                    }
                    1 | 2 => {
                        let heard = things.get(at % things.len()).filter(|_| *kind == 1);
                        let line = Says::Device(Line::Heard { things: heard.cloned().into_iter().collect() });
                        page.join(&Holder::Device, &line).expect("joins");
                    }
                    3 => {
                        let answer = heard(&office.send(&ada(), &sends(page, &[])).expect("answers"));
                        page.join(&server::server(), &Says::Server(answer)).expect("joins");
                    }
                    _ => {
                        let line = Says::Device(Line::Took { things: acknowledged.clone() });
                        page.join(&Holder::Device, &line).expect("joins");
                    }
                }
            }
            if let Some(posted) = posted {
                let (was, is) = (last.0.report.place().at, posted.0.report.place().at);
                prop_assert!(says(posted.clone()) == says(last.clone()) && was == is || says(posted.clone()) != says(last) && was < is);
                last = posted;
            }
            let every = letter(&often);
            if read {
                let now = letter(&seldom);
                prop_assert_eq!(says(now.clone()), says(every));
                let (was, is) = (last.0.report.place().at, now.0.report.place().at);
                if says(now.clone()) == says(last) {
                    prop_assert_eq!(was, is);
                } else {
                    prop_assert!(was < is);
                }
                last = now;
            }
        }
    }
}

#[test]
fn a_write_names_the_wait_that_can_still_end_it() {
    let mut page = opened();
    let over = page.heads().expect("heads");
    let wait = Wait {
        words: "Added.".to_owned(),
        ms: 5_000,
    };
    let titles = ["bread".to_owned()];
    let held = page.hold(&titles, 5, Over::Screen(&over), &wait);
    let held = held.expect("holds");
    let named = |page: &Page| -> Vec<Option<ObjectKey>> {
        let own = page.own().expect("reads");
        own.into_iter().map(|own| own.wait).collect()
    };
    assert_eq!(page.waits(), [(held.clone(), wait)]);
    assert_eq!(named(&page), [Some(held.clone())]);
    page.end(&held, End::Out).expect("ends");
    assert_eq!(named(&page), [None]);
}

/// A write that names heads is made over their history and the person's own writes, and over nothing else that the
/// page holds. A head that the page does not hold stops it.
#[test]
fn a_write_that_names_heads_is_made_over_those_and_no_more() {
    // Someone else writes the same row twice, and the row that this person answers shows the first.
    let mut elsewhere = opened_as("bo");
    let mut writes = || {
        let saw = elsewhere.heads().expect("heads");
        elsewhere
            .seal(&"bread".to_owned(), 5, Over::Screen(&saw))
            .expect("seals");
        elsewhere.heads().expect("heads")
    };
    let (row, later) = (writes(), writes());
    let mut page = opened();
    let sent = Stored {
        letter: letter(&elsewhere),
        ..holding(&[])
    };
    page.join(&server::server(), &Says::Server(sent))
        .expect("the store's report joins");
    assert_eq!(page.heads().expect("heads"), later);

    page.seal(&"bread".to_owned(), 6, Over::Named(&row))
        .expect("the page holds what the row was drawn from");
    // It rests on neither side of the later write, so both are last.
    let tips = page.heads().expect("heads")["store"].clone();
    assert_eq!(tips.len(), 2);
    assert!(tips.contains(&later["store"][0]));
    let deps = format!("deps=('{}',)", row["store"][0]);
    assert!(
        letter(&page)
            .0
            .prints
            .iter()
            .any(|text| { text.contains("actor='ada'") && text.contains(&deps) })
    );

    let written = keys(&page);
    for head in [
        Hash::of_bytes(b"not held").to_string(),
        "no name".to_owned(),
    ] {
        let named = BTreeMap::from([("store".to_owned(), vec![head])]);
        assert!(
            page.seal(&"bread".to_owned(), 7, Over::Named(&named))
                .is_err()
        );
    }
    assert_eq!(keys(&page), written);
}

/// An answer of a store that says it holds `held`, and sends no text.
fn holding(held: &[&ObjectKey]) -> Stored {
    let name = |key: &&ObjectKey| Hash::new(key.0.as_str()).expect("a key is a name");
    Stored {
        letter: Posted(Letter {
            report: Report::Begin {
                place: Place {
                    run: Hash::of_bytes(format!("{held:?}").as_bytes()),
                    at: 0,
                },
                heard: BTreeMap::new(),
                both: held.iter().map(name).collect(),
                more: BTreeSet::new(),
            },
            prints: Vec::new(),
        }),
        refused: BTreeMap::new(),
        values: BTreeMap::new(),
        before: BTreeSet::new(),
    }
}

fn letter(shelf: &Page) -> Posted {
    let letters = shelf.letters().expect("the shelf reads");
    match &letters[&server::server()] {
        Gives::Server(posted) => posted.clone(),
        Gives::Device(_) => panic!("the server is given a letter"),
    }
}

/// What this page's device has once it did all that the page asks.
fn kept(shelf: &Page) -> Vec<Thing> {
    let letters = shelf.letters().expect("the shelf reads");
    let Some(Gives::Device(given)) = letters.get(&Holder::Device) else {
        return Vec::new();
    };
    let thing = |given: &Given| match given {
        Given::Root(root) => Some(root.thing.clone()),
        Given::Unsigned(_) | Given::Replace { .. } => None,
    };
    given.iter().filter_map(thing).collect()
}

/// What the store of record has said of a write.
fn said_of(own: &Standing) -> &Said {
    &own.others[SERVER]
}

/// What a page sends, as its script posts it.
fn sends(shelf: &Page, readings: &[&str]) -> String {
    let letter = letter(shelf);
    serde_json::json!({ "letter": letter, "needs": { "readings": readings, "holds": Holds::Everything } }).to_string()
}

fn heard(answer: &str) -> Stored {
    prodrome_json::from_str(answer).expect("the answer reads")
}

fn keys(shelf: &Page) -> Vec<ObjectKey> {
    let own = shelf.own().expect("the shelf reads");
    own.into_iter().map(|own| own.key).collect()
}

#[test]
fn writes_settle_under_the_heads_and_refused_writes_leave_the_value() {
    let mut shelf = opened();
    let tab = Computes::tab();
    shelf
        .seal(
            &"milk".to_owned(),
            5,
            Over::Screen(&shelf.heads().expect("heads")),
        )
        .expect("a write seals");
    let first = keys(&shelf)[0].clone();
    let read = reading(&shelf, &tab);
    assert_eq!(read.value, BTreeSet::from(["milk".to_owned()]));
    let going = |key: &ObjectKey| (key.clone(), Said::NotYet);
    assert_eq!(gaps(&read), BTreeMap::from([going(&first)]));

    shelf
        .join(&server::server(), &Says::Server(holding(&[&first])))
        .expect("the store's report joins");
    assert!(read_own(&shelf, &tab).is_empty(), "the write is settled");

    shelf
        .seal(
            &"eggs".to_owned(),
            5,
            Over::Screen(&shelf.heads().expect("heads")),
        )
        .expect("a write seals");
    shelf
        .seal(
            &"bread".to_owned(),
            5,
            Over::Screen(&shelf.heads().expect("heads")),
        )
        .expect("a write seals");
    let own = keys(&shelf);
    assert_eq!(own.len(), 3, "each write is stamped after the last");
    shelf
        .join(
            &server::server(),
            &Says::Server(Stored {
                refused: BTreeMap::from([(own[1].0.clone(), "No such row.".to_owned())]),
                ..holding(&[])
            }),
        )
        .expect("the refusal joins");
    let read = reading(&shelf, &tab);
    assert_eq!(
        gaps(&read),
        BTreeMap::from([
            (
                own[1].clone(),
                Said::Refused {
                    words: "No such row.".to_owned()
                }
            ),
            going(&own[2])
        ]),
        "the first write stays settled, and a write about another row does not rest on the refused one"
    );
    assert_eq!(
        read.value,
        BTreeSet::from(["milk".to_owned(), "bread".to_owned()])
    );
}

/// The writes that the store of record has not said that it has, and what it said of each.
fn gaps(read: &Reading<Titles>) -> BTreeMap<ObjectKey, Said> {
    let own = read.own.values().flatten();
    own.map(|(key, write)| (key.clone(), said_of(&write.standing).clone()))
        .filter(|(_, said)| *said != Said::Has)
        .collect()
}

fn read_own(shelf: &Page, computes: &Computes<Page, Titles>) -> Vec<ObjectKey> {
    gaps(&reading(shelf, computes)).into_keys().collect()
}

#[test]
fn a_value_the_store_computed_reads_at_its_heads_with_the_writes_it_does_not_cover() {
    let mut shelf = opened();
    let mut server = Computes::server("titles");
    let read_before = reading(&shelf, &server);
    assert_eq!(read_before.at, None, "no answer has come");

    shelf
        .seal(
            &"milk".to_owned(),
            5,
            Over::Screen(&shelf.heads().expect("heads")),
        )
        .expect("a write seals");
    shelf
        .seal(
            &"eggs".to_owned(),
            6,
            Over::Screen(&shelf.heads().expect("heads")),
        )
        .expect("a write seals");
    let own = keys(&shelf);
    let answer = Stored {
        values: BTreeMap::from([(
            "titles".to_owned(),
            Value(serde_json::json!(["milk", "tea"])),
        )]),
        ..holding(&[&own[0]])
    };
    let wire: Stored = prodrome_json::from_str(&serde_json::to_string(&answer).expect("prints"))
        .expect("the answer reads back");
    assert_eq!(wire, answer);
    shelf
        .join(&server::server(), &Says::Server(answer.clone()))
        .expect("the answer joins");
    let said = server
        .answered(&Says::Server(answer))
        .expect("the answer reads");
    server.heard(&shelf, said).expect("the shelf reads");

    let read = reading(&shelf, &server);
    assert_eq!(
        read.value,
        BTreeSet::from(["milk".to_owned(), "tea".to_owned(), "eggs".to_owned()]),
        "the store's value, and the write its heads do not cover"
    );
    assert_eq!(
        read.at,
        Some(BTreeMap::from([(
            "store".to_owned(),
            vec![own[0].0.clone()]
        )]))
    );
    assert_eq!(
        read_own(&shelf, &server),
        [own[1].clone()],
        "the heads raise the frontier"
    );
}

#[test]
fn a_write_is_still_the_persons_after_a_reload() {
    let mut office = office();
    let frame = office
        .frame(&viewtree::replica::Needs::everything())
        .expect("frames");
    let mut before: Page =
        Shelf::open(&vocabulary(), writer(1, "bea", 0), &frame, &Device::Barred).expect("reads");
    before
        .seal(
            &"eggs".to_owned(),
            5,
            Over::Screen(&before.heads().expect("heads")),
        )
        .expect("seals");
    office.send(&ada(), &sends(&before, &[])).expect("takes");

    let frame = office
        .frame(&viewtree::replica::Needs::everything())
        .expect("frames");
    let after: Page =
        Shelf::open(&vocabulary(), writer(2, "bea", 0), &frame, &Device::Barred).expect("reads");
    assert_eq!(keys(&after), keys(&before));
    assert_eq!(read_own(&after, &Computes::tab()), [], "the store has it");
}

/// The page's clock reads zero at every write from before the page opened, so it cannot say which one is later.
#[test]
fn writes_from_before_the_page_opened_are_read_in_the_order_they_were_made_in() {
    let mut before = opened();
    let made: Vec<ObjectKey> = ["milk", "eggs", "milk", "bread", "milk"]
        .iter()
        .map(|title| {
            before
                .seal(
                    &(*title).to_owned(),
                    0,
                    Over::Screen(&before.heads().expect("heads")),
                )
                .expect("seals")
        })
        .collect();
    let kept = letter(&before);
    let opening = opening_named::<Titles>("example.test").expect("prints");
    let mut after: Page = Shelf::open(
        &vocabulary(),
        writer(2, "ada", 1_000_000),
        &opening,
        &Device::Barred,
    )
    .expect("reads");
    after
        .join(
            &server::server(),
            &Says::Server(Stored {
                letter: kept,
                ..holding(&[])
            }),
        )
        .expect("joins");
    let own = after.own().expect("the shelf reads");
    assert!(own.iter().all(|own| own.at == 0));
    assert_eq!(keys(&after), made);
}

/// A page loaded before an update posts the word this build no longer reads. The store takes nothing of it and says no
/// write is refused, so the page goes on waiting. The write itself is the same text in a letter of this build.
#[test]
fn a_letter_in_the_old_word_is_refused_whole_and_its_write_is_not() {
    let mut office = office();
    let frame = office
        .frame(&viewtree::replica::Needs::everything())
        .expect("frames");
    let mut shelf =
        Shelf::open(&vocabulary(), writer(1, "bea", 0), &frame, &Device::Barred).expect("reads");
    shelf
        .seal(
            &"eggs".to_owned(),
            5,
            Over::Screen(&shelf.heads().expect("heads")),
        )
        .expect("a write seals");
    let waiting = gaps(&reading(&shelf, &Computes::tab()));

    let old = sends(&shelf, &[]).replace("Begin(", "Report(");
    let words = office.send(&ada(), &old).expect_err("the word is gone");
    assert!(words.contains(r#"unknown constructor "Report""#), "{words}");
    assert!(!office.read::<Titles>().expect("reads").contains("eggs"));
    assert_eq!(gaps(&reading(&shelf, &Computes::tab())), waiting);

    office.send(&ada(), &sends(&shelf, &[])).expect("takes");
    assert!(office.read::<Titles>().expect("reads").contains("eggs"));
}

/// A write the office under test refuses, and one it takes.
fn no_bread(event: &Kind) -> Option<String> {
    match Both::side(event) {
        Side::Left(TodoEvent {
            kind: EventKind::Created { text, .. },
            ..
        }) if text == "bread" => Some("No bread.".to_owned()),
        _ => None,
    }
}

fn office() -> Office<Titles> {
    started(10)
}

/// The store of record of the program that has this name.
fn started(run: u8) -> Office<Titles> {
    Office::<Titles>::open(
        &vocabulary(),
        writer(run, "ada", 0),
        "example.test",
        ["milk".to_owned()],
    )
    .expect("the first write prints")
    .judging(no_bread as Asks<Titles>)
    .reading::<Titles>("titles")
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    /// The writes come in any order and in any batches, and each batch comes until the office has judged all of it. The
    /// judge is asked once about each write, what the office says then is what it says when all come at once, and no
    /// refused write is under the heads that it answers. An office that goes on from the record asks about nothing.
    #[test]
    fn an_office_judges_each_write_once_and_answers_by_what_it_judged(
        (written, shuffled) in vec(prop_oneof!["bread", "eggs", "tea"], 1..6)
            .prop_flat_map(|titles| {
                let order: Vec<usize> = (0..titles.len()).collect();
                (Just(titles), Just(order).prop_shuffle())
            }),
        batch in 1..4usize,
    ) {
        let mut tab: Page = Shelf::open(&vocabulary(), writer(1, "bea", 0), &office().frame(&viewtree::replica::Needs::everything()).expect("frames"), &Device::Barred).expect("reads");
        for title in &written {
            tab.seal(title, 1, Over::Screen(&tab.heads().expect("heads"))).expect("seals");
        }
        let sent = letter(&tab).0.prints;
        let asked = Needs { readings: vec!["titles".to_owned()], holds: Holds::Everything };

        let mut at_once = office();
        at_once.receive(&ada(), sent.clone()).expect("takes");
        let asked_about = Cell::new(0);
        let mut in_batches = office().judging(|event: &Kind| {
            asked_about.set(asked_about.get() + 1);
            no_bread(event)
        });
        let order: Vec<String> = shuffled.iter().map(|&i| sent[i].clone()).collect();
        for _each in &sent {
            for part in order.chunks(batch) {
                in_batches.receive(&ada(), part.iter().cloned()).expect("takes");
            }
        }
        // What rests on a refused write is refused with it, and is not asked about.
        prop_assert!(asked_about.get() <= sent.len());

        prop_assert_eq!(in_batches.frame(&asked), at_once.frame(&asked));
        let answer = at_once.send(&ada(), &sends(&tab, &["titles"])).expect("answers");
        prop_assert_eq!(&in_batches.send(&ada(), &sends(&tab, &["titles"])).expect("answers"), &answer);

        let mut again = Office::open(&vocabulary(), writer(10, "ada", 0), "example.test", [])
            .expect("opens")
            .judging(|_: &Kind| Some("It is asked again.".to_owned()))
            .reading::<Titles>("titles");
        again.restore(&in_batches.record()).expect("reads");
        prop_assert_eq!(again.record(), in_batches.record());
        prop_assert_eq!(&again.send(&ada(), &sends(&tab, &["titles"])).expect("answers"), &answer);

        let answer = heard(&answer);
        let mut judged = tab.clone();
        judged.join(&server::server(), &Says::Server(answer.clone())).expect("joins");
        let Computed { heads, .. } = <Page as Answers<Titles>>::answered(&Says::Server(answer), "titles").expect("reads").expect("the server computes");
        let own = judged.own().expect("reads");
        let covered = judged.under(&heads, &own.iter().map(|own| own.key.clone()).collect()).expect("reads");
        for own in own {
            let refused = own.standing.refused().is_some();
            prop_assert_eq!(covered.contains(&own.key), !refused);
            prop_assert_eq!(own.standing.arrived(), !refused);
        }
    }

    /// A page that opens with no server shows what the last page showed, and knows where each write stood, from what the
    /// device kept. Its first letter is the one that the last page would post: the writes that the server never
    /// reported, and nothing that it did. What the device has of a store that began in another way changes nothing.
    #[test]
    fn a_page_with_no_server_shows_what_the_last_one_showed(
        sent in vec(prop_oneof!["bread", "eggs", "tea"], 0..4),
        unsent in vec(prop_oneof!["bread", "eggs", "tea"], 0..4),
        strange in any::<bool>(),
    ) {
        let begins = genesis_named("example.test").expect("begins");
        let writes = |page: &mut Page, titles: &[String]| {
            for title in titles {
                page.seal(title, 5, Over::Screen(&page.heads().expect("heads"))).expect("seals");
            }
        };
        let mut office = office();
        let mut last: Page = Shelf::kept(&vocabulary(), writer(1, "bea", 0), &begins, &Device::Barred).expect("opens");
        writes(&mut last, &sent);
        let answer = heard(&office.send(&ada(), &sends(&last, &[])).expect("answers"));
        last.join(&server::server(), &Says::Server(answer)).expect("joins");
        writes(&mut last, &unsent);

        let mut things = kept(&last);
        if strange {
            let elsewhere = genesis_named("other.example.test").expect("begins");
            let mut other: Page = Shelf::kept(&vocabulary(), writer(3, "bea", 0), &elsewhere, &Device::Barred).expect("opens");
            writes(&mut other, &["salt".to_owned()]);
            let has = holding(&keys(&other).iter().collect::<Vec<_>>());
            other.join(&server::server(), &Says::Server(has)).expect("joins");
            things.extend(kept(&other));
        }
        let next: Page = Shelf::kept(&vocabulary(), writer(2, "bea", 0), &begins, &Device::Lasting { things }).expect("opens");
        prop_assert_eq!(next.heads().expect("heads"), last.heads().expect("heads"));
        prop_assert_eq!(reading(&next, &Computes::tab()).value, reading(&last, &Computes::tab()).value);
        let stood = |page: &Page| -> BTreeMap<ObjectKey, Said> {
            page.own().expect("reads").into_iter().map(|own| (own.key, said_of(&own.standing).clone())).collect()
        };
        prop_assert_eq!(stood(&next), stood(&last));
        let posts = |page: &Page| -> BTreeSet<String> { letter(page).0.prints.into_iter().collect() };
        prop_assert_eq!(posts(&next), posts(&last));
        prop_assert_eq!(posts(&next).is_empty(), unsent.is_empty());
    }

    /// The same answers in any order, and any of them twice, give each write the same standing. A refusal wins over
    /// "has", whichever came first.
    #[test]
    fn a_standing_does_not_know_the_order_of_the_answers(
        said in vec((0..3_usize, prop::sample::select(vec![None, Some("No bread."), Some("No room.")])), 1..5),
        order in vec(any::<prop::sample::Index>(), 0..12),
    ) {
        let mut one = opened();
        let own: Vec<ObjectKey> = ["milk", "bread", "eggs"]
            .map(|title| one.seal(&title.to_owned(), 5, Over::Screen(&one.heads().expect("heads"))).expect("seals"))
            .into();
        let answers: Vec<Stored> = said.iter().map(|(at, words)| match words {
            None => holding(&[&own[*at]]),
            Some(words) => Stored {
                refused: [(own[*at].0.clone(), (*words).to_owned())].into(),
                ..holding(&[])
            },
        }).collect();
        let picked: Vec<usize> = order.iter().map(|pick| pick.index(answers.len())).collect();
        let once: BTreeSet<usize> = picked.iter().copied().collect();
        let mut again = one.clone();
        let mut told: BTreeMap<&ObjectKey, Said> = own.iter().map(|key| (key, Said::NotYet)).collect();
        for at in &once {
            again.join(&server::server(), &Says::Server(answers[*at].clone())).expect("joins");
            let (at, words) = &said[*at];
            let now = words.map_or(Said::Has, |words| Said::Refused { words: words.to_owned() });
            told.entry(&own[*at]).and_modify(|said| *said = now.clone().max(said.clone()));
        }
        for at in picked {
            one.join(&server::server(), &Says::Server(answers[at].clone())).expect("joins");
        }
        let own = one.own().expect("reads");
        prop_assert_eq!(&own, &again.own().expect("reads"));
        for own in &own {
            prop_assert_eq!(said_of(&own.standing), &told[&own.key]);
        }
    }
}

/// A store that comes back from an old copy lacks a write that it had. The page sends the write again, and so does a
/// page that opens afterwards with no server, though its device noted that the store had the write.
#[test]
fn a_store_that_comes_back_from_an_old_copy_gets_the_write_again() {
    let first = office()
        .frame(&viewtree::replica::Needs::everything())
        .expect("frames");
    let mut tab: Page =
        Shelf::open(&vocabulary(), writer(1, "bea", 0), &first, &Device::Barred).expect("reads");
    tab.seal(
        &"tea".to_owned(),
        1,
        Over::Screen(&tab.heads().expect("heads")),
    )
    .expect("seals");
    let asks = |page: &mut Page, store: &mut Office<Titles>| {
        let answer = store.send(&ada(), &sends(page, &[])).expect("answers");
        page.join(&server::server(), &Says::Server(heard(&answer)))
            .expect("joins");
    };
    asks(&mut tab, &mut office());
    let next: Page = Shelf::kept(
        &vocabulary(),
        writer(2, "bea", 0),
        &genesis_named("example.test").expect("begins"),
        &Device::Lasting { things: kept(&tab) },
    )
    .expect("opens");
    assert_eq!(letter(&next).0.prints, Vec::<String>::new());
    for mut page in [tab, next] {
        let mut restored = started(11);
        asks(&mut page, &mut restored);
        asks(&mut page, &mut restored);
        assert!(restored.read::<Titles>().expect("reads").contains("tea"));
    }
}
