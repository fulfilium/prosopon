//! A shelf and an office over the reference todo schema: a write is read at once, settles once it is under the store's heads, and
//! leaves the value once the store refuses it. A value the store of record computed reads at the heads it names, with
//! the person's writes those heads do not cover applied over it.

use std::collections::{BTreeMap, BTreeSet};

use prodrome::composed::{self, Composed};
use prodrome::event::{EventKind, Hash, TodoEvent, canonical, mk_created};
use prodrome::exchange::{Letter, Place, Report};
use prodrome::literal::Datetime;
use prodrome::reference::Todo;
use prodrome::schema::Schema;
use prodrome::schema::both::Both;
use prodrome::schema::side::Side;
use prodrome_wasm_exports::{Opening, Replica, append};
use proptest::collection::vec;
use proptest::prelude::*;
use prosopon_store::office::Office;
use prosopon_store::run::Run;
use prosopon_store::shelf;
use prosopon_store::shelf::{Folded, Posted, Recorded, SERVER, Shelf, Stored, Value, genesis};
use viewtree::replica::{Answers, Computes, Reading, Store as _, Writes};
use viewtree::state::{ObjectKey, Part, Said, Standing, Writers};

type Kind = Composed<Todo>;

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
    fn read(replica: &Replica<Kind>) -> Result<BTreeSet<String>, String> {
        Ok(replica.read()?.events().filter_map(Self::event).collect())
    }
}

fn reading(shelf: &Shelf<Titles>, computes: &Computes<Shelf<Titles>, Titles>) -> Reading<Titles> {
    computes
        .read(shelf, &Writes::of(shelf).expect("the shelf reads"))
        .expect("the shelf reads")
}

fn opened() -> Shelf<Titles> {
    Shelf::new(
        &vocabulary(),
        Run::from([1; 32]),
        "ada",
        0,
        &genesis::<Titles>("example.test").expect("a genesis with a plain name prints"),
    )
    .expect("the genesis reads")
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
    }
}

fn letter(shelf: &Shelf<Titles>) -> Posted {
    let letters = shelf.letters().expect("the shelf reads");
    letters[&shelf::server()].clone()
}

/// What the store of record has said of a write.
fn said_of(own: &Standing) -> &Said {
    &own.others[SERVER]
}

/// What a page sends, as its script posts it.
fn sends(shelf: &Shelf<Titles>, readings: &[&str]) -> String {
    let letter = letter(shelf);
    serde_json::json!({ "letter": letter, "readings": readings }).to_string()
}

fn heard(answer: &str) -> Stored {
    prodrome_json::from_str(answer).expect("the answer reads")
}

fn keys(shelf: &Shelf<Titles>) -> Vec<ObjectKey> {
    let own = shelf.own().expect("the shelf reads");
    own.into_iter().map(|own| own.key).collect()
}

#[test]
fn writes_settle_under_the_heads_and_refused_writes_leave_the_value() {
    let mut shelf = opened();
    let tab = Computes::tab();
    shelf.seal(&"milk".to_owned(), 5).expect("a write seals");
    let first = keys(&shelf)[0].clone();
    let read = reading(&shelf, &tab);
    assert_eq!(read.value, BTreeSet::from(["milk".to_owned()]));
    let going = |key: &ObjectKey| (key.clone(), Said::NotYet);
    assert_eq!(gaps(&read), BTreeMap::from([going(&first)]));

    shelf
        .join(&shelf::server(), &holding(&[&first]))
        .expect("the store's report joins");
    assert!(read_own(&shelf, &tab).is_empty(), "the write is settled");

    shelf.seal(&"eggs".to_owned(), 5).expect("a write seals");
    shelf.seal(&"bread".to_owned(), 5).expect("a write seals");
    let own = keys(&shelf);
    assert_eq!(own.len(), 3, "each write is stamped after the last");
    shelf
        .join(
            &shelf::server(),
            &Stored {
                refused: BTreeMap::from([(own[1].0.clone(), "No such row.".to_owned())]),
                ..holding(&[])
            },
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

fn read_own(shelf: &Shelf<Titles>, computes: &Computes<Shelf<Titles>, Titles>) -> Vec<ObjectKey> {
    gaps(&reading(shelf, computes)).into_keys().collect()
}

#[test]
fn a_value_the_store_computed_reads_at_its_heads_with_the_writes_it_does_not_cover() {
    let mut shelf = opened();
    let mut server = Computes::server("titles");
    let read_before = reading(&shelf, &server);
    assert_eq!(read_before.at, None, "no answer has come");

    shelf.seal(&"milk".to_owned(), 5).expect("a write seals");
    shelf.seal(&"eggs".to_owned(), 6).expect("a write seals");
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
        .join(&shelf::server(), &answer)
        .expect("the answer joins");
    let said = server.answered(&answer).expect("the answer reads");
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
    let frame = office.frame(&[]).expect("frames");
    let mut before: Shelf<Titles> =
        Shelf::new(&vocabulary(), Run::from([1; 32]), "bea", 0, &frame).expect("reads");
    before.seal(&"eggs".to_owned(), 5).expect("seals");
    office.send(&sends(&before, &[])).expect("takes");

    let frame = office.frame(&[]).expect("frames");
    let after: Shelf<Titles> =
        Shelf::new(&vocabulary(), Run::from([2; 32]), "bea", 0, &frame).expect("reads");
    assert_eq!(keys(&after), keys(&before));
    assert_eq!(read_own(&after, &Computes::tab()), [], "the store has it");
}

/// The page's clock reads zero at every write from before the page opened, so it cannot say which one is later.
#[test]
fn writes_from_before_the_page_opened_are_read_in_the_order_they_were_made_in() {
    let mut before = opened();
    let made: Vec<ObjectKey> = ["milk", "eggs", "milk", "bread", "milk"]
        .iter()
        .map(|title| before.seal(&(*title).to_owned(), 0).expect("seals"))
        .collect();
    let kept = letter(&before);
    let opening = genesis::<Titles>("example.test").expect("prints");
    let mut after: Shelf<Titles> = Shelf::new(
        &vocabulary(),
        Run::from([2; 32]),
        "ada",
        1_000_000,
        &opening,
    )
    .expect("reads");
    after
        .join(
            &shelf::server(),
            &Stored {
                letter: kept,
                ..holding(&[])
            },
        )
        .expect("joins");
    let own = after.own().expect("the shelf reads");
    assert!(own.iter().all(|own| own.at == 0));
    assert_eq!(keys(&after), made);
}

/// A page that asks a store of a thousand events for a value holds the genesis and its own write. The first answer
/// settles the write, and nothing the page says after it carries a text, asks for a reading or changes.
#[test]
fn a_page_that_holds_a_part_of_the_store_says_nothing_more_once_its_write_is_there() {
    let mut office = Office::<Titles>::open(
        &vocabulary(),
        Run::from([10; 32]),
        "example.test",
        "ada",
        0,
        [],
    )
    .expect("the genesis prints")
    .reading::<Titles>("titles")
    .values_only();
    office.receive(thousand()).expect("takes");

    let frame = office.frame(&[]).expect("frames");
    let mut shelf: Shelf<Titles> =
        Shelf::new(&vocabulary(), Run::from([1; 32]), "bea", 0, &frame).expect("reads");
    let mut server: Computes<Shelf<Titles>, Titles> = Computes::server("titles");
    let write = shelf.seal(&"milk".to_owned(), 5).expect("seals");
    assert_eq!(server.asks(), Some("titles"));
    let answer = heard(&office.send(&sends(&shelf, &["titles"])).expect("answers"));
    assert_eq!(answer.letter.0.prints, Vec::<String>::new());
    shelf.join(&shelf::server(), &answer).expect("joins");
    let said = server.answered(&answer).expect("the answer reads");
    server.heard(&shelf, said).expect("the shelf reads");
    assert_eq!(keys(&shelf), [write]);
    let read = reading(&shelf, &server);
    assert_eq!((read.value.len(), gaps(&read).len()), (1001, 0));

    let after = letter(&shelf);
    assert_eq!(after.0.prints, Vec::<String>::new());
    for _tick in 0..2 {
        assert_eq!(server.asks(), None);
        let answer = heard(&office.send(&sends(&shelf, &[])).expect("answers"));
        shelf.join(&shelf::server(), &answer).expect("joins");
        let said = server.answered(&answer).expect("the answer reads");
        server.heard(&shelf, said).expect("the shelf reads");
        assert_eq!(letter(&shelf), after);
    }
}

/// The texts of a thousand writes of another person over the genesis.
fn thousand() -> Vec<String> {
    let genesis = genesis::<Titles>("example.test").expect("prints").letter.0;
    let mut replica = Replica::<Kind>::at(
        vocabulary(),
        Opening::stranger(&serde_json::json!(genesis.prints).to_string()).expect("reads"),
    );
    let at = |n: i64| {
        let when = chrono::DateTime::from_timestamp_millis(n).expect("a date");
        prodrome::fpl::datetime_of(when.naive_utc()).expect("a date")
    };
    let mut texts = Vec::new();
    for n in 0..1000 {
        let print = Titles::print(&format!("task-{n}"), at(n), "ada").expect("prints");
        let sealed: serde_json::Value =
            serde_json::from_str(&append(&mut replica, &print, None).expect("seals"))
                .expect("reads");
        for object in sealed["objects"].as_array().expect("a list") {
            texts.push(object["text"].as_str().expect("a text").to_owned());
        }
    }
    texts
}

/// A page loaded before an update posts the word this build no longer reads. The store takes nothing of it and says no
/// write is refused, so the page goes on waiting. The write itself is the same text in a letter of this build.
#[test]
fn a_letter_in_the_old_word_is_refused_whole_and_its_write_is_not() {
    let mut office = office();
    let frame = office.frame(&[]).expect("frames");
    let mut shelf = Shelf::new(&vocabulary(), Run::from([1; 32]), "bea", 0, &frame).expect("reads");
    shelf.seal(&"eggs".to_owned(), 5).expect("a write seals");
    let waiting = gaps(&reading(&shelf, &Computes::tab()));

    let old = sends(&shelf, &[]).replace("Begin(", "Report(");
    let words = office.send(&old).expect_err("the word is gone");
    assert!(words.contains(r#"unknown constructor "Report""#), "{words}");
    assert!(!office.read::<Titles>().expect("reads").contains("eggs"));
    assert_eq!(gaps(&reading(&shelf, &Computes::tab())), waiting);

    office.send(&sends(&shelf, &[])).expect("takes");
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
    started(Run::from([10; 32]))
}

/// The store of record of the program that has this name.
fn started(run: Run) -> Office<Titles> {
    Office::<Titles>::open(
        &vocabulary(),
        run,
        "example.test",
        "ada",
        0,
        ["milk".to_owned()],
    )
    .expect("the first write prints")
    .judging(no_bread)
    .reading::<Titles>("titles")
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    /// Two offices that took the same objects in a different order and in different batches answer the same, and no
    /// refused write is under the heads either answers.
    #[test]
    fn an_office_answers_by_what_it_took_and_not_how(
        (written, shuffled) in vec(prop_oneof!["bread", "eggs", "tea"], 1..6)
            .prop_flat_map(|titles| {
                let order: Vec<usize> = (0..=titles.len()).collect();
                (Just(titles), Just(order).prop_shuffle())
            }),
        batch in 1..4usize,
    ) {
        let mut tab: Shelf<Titles> =
            Shelf::new(&vocabulary(), Run::from([1; 32]), "bea", 0, &office().frame(&[]).expect("frames")).expect("reads");
        for title in &written {
            tab.seal(title, 1).expect("seals");
        }
        let mut sent = letter(&tab).0.prints;
        sent.extend(genesis::<Titles>("example.test").expect("prints").letter.0.prints);
        let asked = ["titles".to_owned()];

        let mut at_once = office();
        at_once.receive(sent.clone()).expect("takes");
        let mut in_batches = office();
        let order: Vec<String> = shuffled.iter().map(|&i| sent[i].clone()).collect();
        for part in order.chunks(batch) {
            in_batches.receive(part.iter().cloned()).expect("takes");
        }

        prop_assert_eq!(in_batches.frame(&asked), at_once.frame(&asked));
        let answer = at_once.send(&sends(&tab, &["titles"])).expect("answers");
        prop_assert_eq!(&in_batches.send(&sends(&tab, &["titles"])).expect("answers"), &answer);
        let answer = heard(&answer);
        let mut judged = tab.clone();
        judged.join(&shelf::server(), &answer).expect("joins");
        let (heads, _) = <Shelf<Titles> as Answers<Titles>>::answered(&answer, "titles").expect("reads");
        let covered = judged.history(&heads).expect("reads");
        for own in judged.own().expect("reads") {
            let refused = own.standing.refused().is_some();
            prop_assert_eq!(covered.contains(&own.key), !refused);
            prop_assert_eq!(own.standing.arrived(), !refused);
        }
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
            .map(|title| one.seal(&title.to_owned(), 5).expect("seals"))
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
            again.join(&shelf::server(), &answers[*at]).expect("joins");
            let (at, words) = &said[*at];
            let now = words.map_or(Said::Has, |words| Said::Refused { words: words.to_owned() });
            told.entry(&own[*at]).and_modify(|said| *said = now.clone().max(said.clone()));
        }
        for at in picked {
            one.join(&shelf::server(), &answers[at]).expect("joins");
        }
        let own = one.own().expect("reads");
        prop_assert_eq!(&own, &again.own().expect("reads"));
        for own in &own {
            prop_assert_eq!(said_of(&own.standing), &told[&own.key]);
        }
    }
}

/// A store that comes back from an old copy lacks a write that it had. The page sends the write again.
#[test]
fn a_store_that_comes_back_from_an_old_copy_gets_the_write_again() {
    let first = office().frame(&[]).expect("frames");
    let mut tab: Shelf<Titles> =
        Shelf::new(&vocabulary(), Run::from([1; 32]), "bea", 0, &first).expect("reads");
    tab.seal(&"tea".to_owned(), 1).expect("seals");
    let mut asks = |store: &mut Office<Titles>| {
        let answer = store.send(&sends(&tab, &[])).expect("answers");
        tab.join(&shelf::server(), &heard(&answer)).expect("joins");
    };
    let mut restored = started(Run::from([11; 32]));
    asks(&mut office());
    asks(&mut restored);
    asks(&mut restored);
    assert!(restored.read::<Titles>().expect("reads").contains("tea"));
}
