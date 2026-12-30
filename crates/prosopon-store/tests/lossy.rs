//! A schema's reader can keep less than a print holds (prodrome law 209). Such an object has no print to send, so the
//! answer or the device line that brings it does not read, and the page goes on to write its letter without it.

use std::convert::Infallible;

use prodrome::dag::Dag;
use prodrome::event::{Actor, canonical};
use prodrome::fold::sole::{One, Only, Whole};
use prodrome::literal::codec::{Constructor, Fields, Literal};
use prodrome::literal::{Datetime, ProdromeError, Value};
use prodrome::schema::Schema;
use prodrome::schema::headed::{Body, Event, Stored};
use prodrome::store::{MemoryStore, Replica as _};
use prosopon::{Device, Line, Thing};
use prosopon_store::proof::{Session, Writer};
use prosopon_store::run::Run;
use prosopon_store::server::{self, Says, Server, opening_named};
use prosopon_store::shelf::{Recorded, Shelf};
use viewtree::replica::Store as _;
use viewtree::state::{Holder, Part, Writers};

const NOTED: Constructor = ("Noted", &["note", "at", "actor", "mood"]);

/// Keeps the mood that it reads.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Kept(String);

/// Reads the mood and keeps nothing of it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Lossy;

macro_rules! body {
    ($body:ident, |$of:ident| $mood:expr, |$read:ident| $make:expr) => {
        impl Stored for $body {
            const NAME: &'static str = "Noted";
            const EVENTS: &'static [Constructor] = &[NOTED];

            fn fields(&self) -> (Constructor, Vec<Value>) {
                let $of = self;
                (NOTED, vec![$mood.to_value()])
            }

            fn parse(fields: &mut Fields) -> Result<(String, Self), ProdromeError> {
                let $read: String = fields.get("mood")?;
                Ok((fields.get("note")?, $make))
            }
        }

        impl Body for $body {
            type Key = String;
            type Register = Only;
            type Registers<'a> = One<'a, Whole<Event<$body>>>;
            type Refusal = Infallible;

            fn writes(&self) -> impl Iterator<Item = Only> {
                std::iter::once(Only)
            }
        }
    };
}

body!(Kept, |kept| kept.0.clone(), |mood| Kept(mood));
body!(Lossy, |_lossy| "plain".to_owned(), |_mood| Lossy);

struct Notes;

impl Part for Notes {
    type Value = ();
    type Event = String;
    type Key = String;
    const WRITERS: Writers = Writers::Commute;
    fn apply((): &mut (), _: &String) {}
    fn key(event: &String) -> String {
        event.clone()
    }
}

impl Recorded for Notes {
    type Kind = Event<Lossy>;
    fn print(note: &String, at: Datetime, actor: &str) -> Result<String, String> {
        let actor = Actor::new(actor).map_err(|e| e.to_string())?;
        Ok(canonical(&Event::of(note.clone(), at, actor, Lossy)))
    }
    fn event(_: &Event<Lossy>) -> Option<String> {
        None
    }
}

#[test]
fn what_brings_an_object_with_no_print_does_not_read_and_leaves_a_letter() {
    let opening = opening_named::<Notes>("example.test").expect("a genesis");
    let store = MemoryStore::<Event<Kept>>::default();
    let genesis = Dag::<Event<Kept>>::from_texts(
        &<Event<Kept> as Schema>::Vocabulary::default(),
        opening.letter.0.prints.iter().map(String::as_str),
    );
    for (_, object) in genesis.held() {
        store.put(object.clone()).expect("begins");
    }
    let actor = Actor::new("ada").expect("an actor");
    let at = Datetime::new(2026, 10, 1, 9, 0, 0, 0).expect("an instant");
    let glad = Event::of("n1".to_owned(), at, actor, Kept("glad".to_owned()));
    let name = store.append(glad).expect("appends");
    let text = String::from_utf8(store.kept(&name).expect("kept")).expect("text");

    let mut answer = opening.clone();
    answer.letter.0.prints = vec![text.clone()];
    let heard = Line::Heard {
        things: vec![Thing::from(text)],
    };
    for (from, line) in [
        (Holder::Device, Says::Device(heard)),
        (server::server(), Says::Server(answer)),
    ] {
        let writer = Writer::session(Run::from([1; 32]), "ada", 0).expect("an actor");
        let mut page: Shelf<Notes, Session, Server> = Shelf::open(
            &<Event<Lossy> as Schema>::Vocabulary::default(),
            writer,
            &opening,
            &Device::Barred,
        )
        .expect("opens");
        assert!(page.join(&from, &line).is_err());
        page.letters().expect("the page writes its letters");
    }
}
