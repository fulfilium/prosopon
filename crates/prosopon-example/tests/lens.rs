//! Law H for the count of tasks added, by `viewtree::laws::lens`: over any office log of tasks, some of its writes
//! refused, one own add counts one. And over any history of two writers, the count and the tasks that a page got once
//! move on, by `viewtree::laws::moves_on`.

use std::cell::Cell;

use proptest::prelude::*;
use proptest::test_runner::{Config, TestRunner};
use prosopon::Device;
use prosopon_example::added::Added;
use prosopon_example::office::{self, CLOSED};
use prosopon_example::tasks::{Event, Standing, Tasks, vocabulary};
use prosopon_store::office::Office;
use prosopon_store::proof::{Session, Writer};
use prosopon_store::run::Run;
use prosopon_store::server::{Gives, Says, Server, server};
use prosopon_store::shelf::Shelf;
use viewtree::laws::{lens, moves_on};
use viewtree::replica::{Folds, Over, Store as _};
use viewtree::state::Part;

/// When the page's clock read zero, in ms since 1970: the first moment of 2027 in UTC.
const EPOCH: u64 = 1_798_761_600_000;

/// A write about one of four tasks: the office's two, of which it refuses every lifecycle write about `CLOSED`, and
/// two others.
fn event() -> impl Strategy<Value = Event> {
    let id = prop::sample::select(vec!["report", CLOSED, "one", "two"]).prop_map(str::to_owned);
    prop_oneof![
        id.clone().prop_map(|id| Event::Add {
            title: format!("Task {id}"),
            id
        }),
        id.clone().prop_map(|id| Event::Take { id }),
        id.prop_map(|id| Event::Undo { id }),
    ]
}

type Page = Shelf<Tasks, Session, Server>;

/// The value of `P` over the page, which got all that the office holds.
fn read<P: Part<Event = Event>>(page: &Page) -> Result<P::Value, String>
where
    Page: Folds<P>,
{
    Ok(page.fold()?.ok_or("a part of the store")?.value)
}

/// The page of `actor`, over what the office holds.
fn page(actor: &str, office: &Office<Tasks>) -> Page {
    let writer = Writer::session(Run::from([2; 32]), actor, EPOCH).expect("an actor");
    let frame = office
        .frame(&viewtree::replica::Needs::everything())
        .expect("a frame");
    Shelf::open(
        &vocabulary().expect("admits"),
        writer,
        &frame,
        &Device::Barred,
    )
    .expect("a shelf")
}

proptest! {
    #[test]
    fn law_h_for_added(log in prop::collection::vec(event(), 0..6), id in "[a-z]{1,4}") {
        let mut office = office::open(Run::from([1; 32])).expect("an office");
        let mut other = page("bea", &office);
        for (at, event) in log.iter().enumerate() {
            other.seal(event, at as u64, Over::Screen(&other.heads().expect("heads"))).expect("a write seals");
        }
        let mut own = other.own().expect("own writes");
        own.sort_by_key(|own| own.at);
        prop_assert_eq!(
            own.iter().map(|own| own.event.clone()).collect::<Vec<_>>(),
            log
        );
        let Some(Gives::Server(written)) = other.letters().expect("a letter").remove(&server()) else {
            panic!("the server is given a letter");
        };
        let bea = Writer::session(Run::from([2; 32]), "bea", EPOCH).expect("an actor");
        office.receive(&bea.actor, written.0.prints).expect("the office takes them");
        let page = page("ada", &office);
        let add = Event::Add { title: format!("Task {id}"), id };
        prop_assert_eq!(
            lens::<_, Added>(&page, read::<Added>, &add),
            Ok(())
        );
    }
}

/// Bo's page and Ada's. Each writes over what it has, and at times they meet at the office.
fn histories() -> impl Strategy<Value = Vec<(bool, bool, bool)>> {
    prop::collection::vec(any::<(bool, bool, bool)>(), 1..12)
}

/// The page tells the office all it has, and hears all that the office has.
fn meet(page: &mut Page, office: &mut Office<Tasks>) {
    let mut letters = page.letters().expect("a letter");
    if let Some(Gives::Server(posted)) = letters.remove(&server()) {
        let ada = Writer::session(Run::from([2; 32]), "ada", EPOCH).expect("an actor");
        office
            .receive(&ada.actor, posted.0.prints)
            .expect("the office takes them");
    }
    let frame = office
        .frame(&viewtree::replica::Needs::everything())
        .expect("a frame");
    page.join(&server(), &Says::Server(frame))
        .expect("the page takes them");
}

/// Ada's page as it was after each step, and as it is after the last.
fn played(steps: Vec<(bool, bool, bool)>) -> (Vec<Page>, Page) {
    let mut office = office::open(Run::from([1; 32])).expect("an office");
    let mut pages = [page("ada", &office), page("bea", &office)];
    let mut held = vec![pages[0].clone()];
    for (at, (bea, other, meets)) in steps.into_iter().enumerate() {
        let page = &mut pages[usize::from(bea)];
        let id = if other { "report" } else { "one" }.to_owned();
        let tasks = read::<Tasks>(page).expect("reads");
        let event = match tasks.get(&id).map(|task| task.standing) {
            None => Event::Add {
                title: format!("Task {id}"),
                id,
            },
            Some(Standing::Open) => Event::Take { id },
            Some(Standing::Done | Standing::Disputed) => Event::Undo { id },
        };
        page.seal(
            &event,
            at as u64,
            Over::Screen(&page.heads().expect("heads")),
        )
        .expect("a write seals");
        if meets {
            for page in &mut pages {
                meet(page, &mut office);
            }
        }
        held.push(pages[0].clone());
    }
    let [ada, _] = pages;
    (held, ada)
}

/// The law, and that it says something: of the pairs of pages with news between them, most values move on, so a
/// `since` that never knows does not pass.
#[test]
fn a_value_moves_on() {
    let (news, added, tasks) = (Cell::new(0), Cell::new(0), Cell::new(0));
    TestRunner::new(Config::with_cases(256))
        .run(&histories(), |steps| {
            let (held, now) = played(steps);
            for was in &held {
                let counts = moves_on::<_, Added>(was, &now, read::<Added>);
                let moves = moves_on::<_, Tasks>(was, &now, read::<Tasks>);
                let (counts, moves) = (
                    counts.map_err(TestCaseError::fail)?,
                    moves.map_err(TestCaseError::fail)?,
                );
                if was.heads() != now.heads() {
                    news.set(news.get() + 1);
                    added.set(added.get() + usize::from(counts.is_some()));
                    tasks.set(tasks.get() + usize::from(moves.is_some()));
                }
            }
            Ok(())
        })
        .expect("the law holds");
    let (news, added, tasks) = (news.get(), added.get(), tasks.get());
    assert_eq!(added, news, "a count moves over every history");
    assert!(tasks * 4 > news, "of {news} the tasks moved {tasks} times");
}
