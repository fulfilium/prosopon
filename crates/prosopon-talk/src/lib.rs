//! A talk of two people on a signed shelf, as long as it is asked to be. Ada's copy is on the page, and Bo's further
//! messages wait as letters: a press takes the next one, as a socket would. `web/e2e/talk-measure.ts` times it.
#![forbid(unsafe_code)]

use std::collections::{BTreeMap, VecDeque};

use chrono::DateTime;
use components::{Answered, Back, By, Go, Message, Reached, button, column, label, page, talk};
use prodrome::change::mk_change;
use prodrome::dag::Dag;
use prodrome::declared::{Datum, Declaration, Declared};
use prodrome::event::{Actor, Envelope, Hash, parse_event, seal_hash};
use prodrome::fpl::{datetime_of, instant_of};
use prodrome::genesis::mk_genesis;
use prodrome::literal::{Datetime, Value, print_literal};
use prodrome::schema::Schema;
use prodrome::sign::{PublicKey, Secret};
use prodrome::snapshot::{Attestation, attest};
use prosopon::kept::{Line, Thing};
use prosopon_store::shelf::Recorded;
use prosopon_store::signed::{Shelf, Writer, added, meet, person};
use viewtree::optic::All;
use viewtree::replica::Store as _;
use viewtree::state::{Holder, Part, Writers};
use viewtree::{Moment, Node, Program};

/// Each message is a key of its own, so none replaces another.
const SCHEMA: &str = "Schema(key='id', events=(\
    Event(name='Said', fields=(Field(name='id', type=Text()), Field(name='at', type=Instant()), \
    Field(name='actor', type=Text()), Field(name='words', type=Text()))),), registers=(\
    Register(name='words', order=Discrete(), inflationary=False, writes=(Write(event='Said', field='words'),)),))";

/// The letters that wait for a press.
const WAITING: usize = 20;

/// The messages, by their ids.
struct Said;

impl Part for Said {
    type Value = BTreeMap<String, String>;
    /// A message's id, and its words.
    type Event = (String, String);
    type Key = String;
    const WRITERS: Writers = Writers::Commute;
    fn apply(value: &mut Self::Value, (id, words): &Self::Event) {
        value.insert(id.clone(), words.clone());
    }
    fn key((id, _): &Self::Event) -> String {
        id.clone()
    }
}

impl Recorded for Said {
    type Kind = Declared;
    fn print((id, words): &Self::Event, at: Datetime, actor: &str) -> Result<String, String> {
        let at = print_literal(&Value::Datetime(at));
        let words = print_literal(&Value::str(words.as_str()));
        Ok(format!(
            "Said(id='{id}', at={at}, actor='{actor}', words={words})"
        ))
    }
    fn event(said: &Declared) -> Option<Self::Event> {
        let [Datum::Text(id), _, _, Datum::Text(words)] = said.data() else {
            return None;
        };
        Some((id.clone(), words.clone()))
    }
}

/// Ada's copy, and the letters of Bo that have not reached it.
#[derive(Clone)]
pub struct Talk {
    root: PublicKey,
    ada: Shelf<Said>,
    bo: Holder,
    waiting: VecDeque<Vec<Thing>>,
}

/// Message `n` of the talk. Ada writes the even ones and Bo the odd ones.
fn message(n: usize) -> (String, String) {
    let words = format!("Message {n}: shall we meet by the river on Saturday?");
    (n.to_string(), words)
}

/// A message a second, in ms since 1970, from a day that the figures do not depend on.
fn sent(n: usize) -> u64 {
    1_800_000_000_000 + 1000 * n as u64
}

fn said(schema: &Declaration, n: usize) -> Result<Declared, String> {
    let actor = if n.is_multiple_of(2) { "ada" } else { "bo" };
    let at = i64::try_from(sent(n)).map_err(words)?;
    let at = DateTime::from_timestamp_millis(at).ok_or("past the calendar")?;
    let at = datetime_of(at.naive_utc()).map_err(words)?;
    parse_event(schema, &Said::print(&message(n), at, actor)?).map_err(words)
}

/// The talk as [`Shelf::seal`] would have left it: each message a change that replaces nothing, with its writer's
/// signature, and a snapshot wherever the tips pass 32. `seal` reads the whole talk to find what a message replaces,
/// which is too slow to write thousands with.
fn written(
    schema: &Declaration,
    first: Vec<Envelope<Declared>>,
    genesis: Hash,
    writers: [&Secret; 2],
    messages: usize,
) -> Result<Vec<Envelope<Declared>>, String> {
    let named = |object: Envelope<Declared>| (seal_hash(&object), object);
    let mut held = Dag::from_iter([]);
    held.grow(first.iter().cloned().map(named).collect());
    let mut objects = first;
    let mut add = |held: &mut Dag<Declared>, object: Envelope<Declared>| {
        let name = seal_hash(&object);
        held.grow([(name, object.clone())].into());
        objects.push(object);
        name
    };
    for n in 0..messages {
        let change = mk_change(genesis, Vec::new(), said(schema, n)?).map_err(words)?;
        let change = add(&mut held, Envelope::Change(change));
        let signed = writers[n % 2].sign_whole(&held, &change).map_err(words)?;
        add(&mut held, Envelope::Signed(signed));
        if held.tips().len() > 32
            && let Attestation::Fresh(snapshot) = attest(&held, genesis).map_err(words)?
        {
            add(&mut held, Envelope::Snapshot(snapshot));
        }
    }
    Ok(objects)
}

impl Talk {
    /// A talk of `messages`, with [`WAITING`] more of Bo's on their way.
    fn new([root, ada, bo]: &[String; 3], messages: usize) -> Result<Talk, String> {
        let secret = |seed: &String| Secret::new(seed).map_err(words);
        let (root, ada, bo) = (secret(root)?, secret(ada)?, secret(bo)?);
        let start = mk_genesis("talk", &root.public().as_str()[..32]).map_err(words)?;
        let begins = Envelope::<Declared>::Genesis(start.clone());
        let actor = |name| Actor::new(name).map_err(words);
        let keys = [(actor("ada")?, ada.public()), (actor("bo")?, bo.public())];
        let first = [begins.clone()].into_iter();
        let first = first.chain(added(&start, &root, &keys)).collect();
        let vocabulary = Declaration::admit(SCHEMA).map_err(|refusal| refusal.detail)?;
        let whole = written(
            &vocabulary,
            first,
            seal_hash(&begins),
            [&ada, &bo],
            messages,
        )?;
        let copy = |name, mine: &Secret, other: &Secret| {
            let writer = Writer {
                actor: actor(name)?,
                secret: mine.clone(),
                root: root.public(),
                epoch: 0,
                letter: 64 << 10,
            };
            Ok::<_, String>(Shelf::<Said>::new(
                vocabulary.clone(),
                writer,
                start.clone(),
                whole.clone(),
                [],
                [other.public()],
            ))
        };
        let (mut ada_side, mut bo_side) = (copy("ada", &ada, &bo)?, copy("bo", &bo, &ada)?);
        // Ada then knows that Bo has the talk.
        meet(&mut ada_side, &mut bo_side)?;
        let to_ada = person(&ada.public());
        let mut waiting = VecDeque::new();
        for n in (messages..).filter(|n| n % 2 == 1).take(WAITING) {
            bo_side.seal(&message(n), sent(n))?;
            let things = said_to(&bo_side, &to_ada)?;
            let took = things.clone();
            bo_side.join(&to_ada, &Line::Took { things: took })?;
            waiting.push_back(things);
        }
        let mut talk = Talk {
            root: root.public(),
            ada: ada_side,
            bo: person(&bo.public()),
            waiting,
        };
        talk.keep()?;
        Ok(talk)
    }

    fn keep(&mut self) -> Result<(), String> {
        let things = said_to(&self.ada, &Holder::Device)?;
        self.ada.join(&Holder::Device, &Line::Took { things })
    }

    /// The next letter comes: it is joined, and what it brought is kept.
    fn arrive(&mut self) -> Result<(), String> {
        let Some(things) = self.waiting.pop_front() else {
            return Ok(());
        };
        mark("exchange:start");
        self.ada.join(&self.bo, &Line::Heard { things })?;
        self.keep()?;
        mark("exchange:end");
        Ok(())
    }

    fn messages(&self) -> Result<BTreeMap<(i64, Hash), Message>, String> {
        mark("by:start");
        let writes = self.ada.by(&self.root).map_err(words)?;
        mark("by:end");
        let said = writes.into_iter().filter_map(|write| {
            let (_, words) = Said::event(write.event)?;
            let at = instant_of(write.event.at()).and_utc().timestamp_millis();
            let by = if write.event.actor().as_str() == "ada" {
                By::Me(Reached::Saved)
            } else {
                By::Other("Bo".to_owned())
            };
            let message = Message {
                by,
                at: Moment(at),
                words,
            };
            Some(((at, write.name), message))
        });
        Ok(said.collect())
    }
}

/// What `shelf` has to say to `holder`.
fn said_to(shelf: &Shelf<Said>, holder: &Holder) -> Result<Vec<Thing>, String> {
    let letters = shelf.letters()?.remove(holder).into_iter().flatten();
    Ok(letters.map(|letter| letter.thing).collect())
}

fn words(error: impl std::fmt::Display) -> String {
    error.to_string()
}

/// A mark of the page's clock, which the measure reads.
#[cfg(target_arch = "wasm32")]
fn mark(name: &str) {
    #[wasm_bindgen::prelude::wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(js_namespace = performance)]
        fn mark(name: &str);
    }
    mark(name);
}

#[cfg(not(target_arch = "wasm32"))]
fn mark(_: &str) {}

/// The program.
pub struct OneTalk;

#[derive(Clone)]
pub enum Msg {
    Arrive,
    /// A message has nothing to tap here.
    Said,
}

impl Program for OneTalk {
    type Model = Result<Talk, String>;
    type Msg = Msg;
    type Effect = viewtree::node::Never;
    /// The seeds of the root's key, of Ada's and of Bo's, and how many messages the talk has.
    type Flags = ([String; 3], usize);
    type Slot = viewtree::node::Never;
    type Sub = viewtree::node::Never;

    fn init((seeds, messages): Self::Flags) -> (Self::Model, Vec<Self::Effect>) {
        (Talk::new(&seeds, messages), Vec::new())
    }

    fn update(model: &mut Self::Model, msg: Msg) -> Vec<Self::Effect> {
        if let (Ok(talk), Msg::Arrive) = (&mut *model, msg)
            && let Err(error) = talk.arrive()
        {
            *model = Err(error);
        }
        Vec::new()
    }

    fn view(model: &Self::Model) -> Node<Msg> {
        let messages = match model.as_ref().map(Talk::messages) {
            Ok(Ok(messages)) => messages,
            Ok(Err(error)) => return label(error),
            Err(error) => return label(error.clone()),
        };
        let said = talk(
            &All::new(),
            &messages,
            Answered::In,
            0,
            "Nothing said.",
            &(),
            |_, message: &Message, ()| message.clone(),
            |(_, name)| name.to_hex(),
            |_, ()| Msg::Said,
        );
        page(
            "Ada and Bo",
            Back::Nowhere,
            column([
                ("arrive", button("A letter arrives", Go::Act(Msg::Arrive))),
                ("talk", said),
            ]),
        )
    }
}

impl viewtree::host::Silent for OneTalk {}

#[cfg(target_arch = "wasm32")]
viewtree::export_element!(TalkPage = OneTalk);
