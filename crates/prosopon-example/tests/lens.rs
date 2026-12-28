//! Law H for the count of tasks added, by `viewtree::laws::lens`: over any office log of tasks, some of its writes
//! refused, one own add counts one.

use proptest::prelude::*;
use prosopon::Device;
use prosopon_example::added::Added;
use prosopon_example::office::{self, CLOSED};
use prosopon_example::tasks::{Event, Tasks, vocabulary};
use prosopon_store::office::Office;
use prosopon_store::proof::{Session, Writer};
use prosopon_store::run::Run;
use prosopon_store::server::{Gives, Server, server};
use prosopon_store::shelf::Shelf;
use viewtree::laws::lens;
use viewtree::replica::{Folds, Store as _};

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

/// The page of `actor`, over what the office holds.
fn page(actor: &str, office: &Office<Tasks>) -> Page {
    let writer = Writer::session(Run::from([2; 32]), actor, EPOCH).expect("an actor");
    let frame = office.frame(&[]).expect("a frame");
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
            other.seal(event, at as u64, &other.heads().expect("heads")).expect("a write seals");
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
            lens::<_, Added>(&page, <Page as Folds<Added>>::fold, &add),
            Ok(())
        );
    }
}
