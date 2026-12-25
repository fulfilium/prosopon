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
use prodrome::exchange::Letter;
use prodrome::fpl::{datetime_of, instant_of};
use prodrome::genesis::mk_genesis;
use prodrome::literal::{ProdromeError, Value, print_literal};
use prodrome::schema::Schema;
use prodrome::sign::{KeyAdded, PublicKey, Secret};
use prodrome::snapshot::{Attestation, attest};
use prosopon_store::signed::Shelf;
use viewtree::optic::All;
use viewtree::{Moment, Node, Program};

/// Each message is a key of its own, so none replaces another.
const SCHEMA: &str = "Schema(key='id', events=(\
    Event(name='Said', fields=(Field(name='id', type=Text()), Field(name='at', type=Instant()), \
    Field(name='actor', type=Text()), Field(name='words', type=Text()))),), registers=(\
    Register(name='words', order=Discrete(), inflationary=False, writes=(Write(event='Said', field='words'),)),))";

/// The letters that wait for a press.
const WAITING: usize = 20;

/// The most bytes of prints a letter of the setup carries: the whole talk.
const ALL: usize = usize::MAX;

/// What one letter carries at most, as a page asks it.
const LIMIT: usize = 64 << 10;

/// Ada's copy, and the letters of Bo that have not reached it.
#[derive(Clone)]
pub struct Talk {
    schema: Declaration,
    root: PublicKey,
    ada: Shelf<Declared>,
    waiting: VecDeque<String>,
}

/// Message `n` of the talk. Ada writes the even ones and Bo the odd ones.
fn said(schema: &Declaration, n: usize) -> Result<Declared, ProdromeError> {
    let actor = if n.is_multiple_of(2) { "ada" } else { "bo" };
    // A message a second, from a day that the figures do not depend on.
    let at = DateTime::from_timestamp(1_800_000_000 + i64::try_from(n).unwrap_or(i64::MAX), 0)
        .ok_or_else(|| ProdromeError::invalid("past the calendar"))?;
    let at = print_literal(&Value::Datetime(datetime_of(at.naive_utc())?));
    let words = print_literal(&Value::str(format!(
        "Message {n}: shall we meet by the river on Saturday?"
    )));
    let event = format!("Said(id='{n}', at={at}, actor='{actor}', words={words})");
    parse_event::<Declared>(schema, &event)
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
) -> Result<Vec<Envelope<Declared>>, ProdromeError> {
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
        let change = mk_change(genesis, Vec::new(), said(schema, n)?)?;
        let change = add(&mut held, Envelope::Change(change));
        let signed = writers[n % 2].sign_whole(&held, &change)?;
        add(&mut held, Envelope::Signed(signed));
        if held.tips().len() > 32
            && let Attestation::Fresh(snapshot) = attest(&held, genesis)?
        {
            add(&mut held, Envelope::Snapshot(snapshot));
        }
    }
    Ok(objects)
}

impl Talk {
    /// A talk of `messages`, with [`WAITING`] more of Bo's on their way.
    fn new([root, ada, bo]: &[String; 3], messages: usize) -> Result<Talk, ProdromeError> {
        let (root, ada, bo) = (Secret::new(root)?, Secret::new(ada)?, Secret::new(bo)?);
        let schema =
            Declaration::admit(SCHEMA).map_err(|refusal| ProdromeError::invalid(refusal.detail))?;
        let start = mk_genesis("talk", &root.public().as_str()[..32])?;
        let genesis = seal_hash(&Envelope::<Declared>::Genesis(start.clone()));
        let mut first = Vec::new();
        for (actor, key) in [("ada", ada.public()), ("bo", bo.public())] {
            let actor = Actor::new(actor)?;
            let added = Envelope::KeyAdded(KeyAdded {
                genesis,
                actor,
                key,
            });
            let signed = Envelope::Signed(root.sign(&seal_hash(&added)));
            first.extend([added, signed]);
        }
        let talk = written(
            &schema,
            [Envelope::Genesis(start.clone())]
                .into_iter()
                .chain(first)
                .collect(),
            genesis,
            [&ada, &bo],
            messages,
        )?;
        let copy = |mine: &Secret, other: &Secret| {
            Shelf::new(
                schema.clone(),
                start.clone(),
                mine.clone(),
                [root.public()],
                talk.clone(),
                [other.public()],
            )
        };
        let (mut ada_side, mut bo_side) = (copy(&ada, &bo), copy(&bo, &ada));
        // Each says what it has, until neither owes the other: Ada then knows that Bo has the talk.
        let (mut from, mut to) = (&mut ada_side, &mut bo_side);
        let mut carried = from.greet(ALL)?;
        while let Some(letter) = carried.into_values().next() {
            carried = to.exchange([Letter::parse(&letter.print())?], ALL)?;
            std::mem::swap(&mut from, &mut to);
        }
        let to_ada = ada.public();
        let mut waiting = VecDeque::new();
        for n in (messages..).filter(|n| n % 2 == 1).take(WAITING) {
            let written = bo_side.seal(said(&schema, n)?)?;
            let letter = bo_side
                .tell(&written)?
                .remove(&to_ada)
                .ok_or_else(|| ProdromeError::invalid("no letter for Ada"))?;
            waiting.push_back(letter.print());
        }
        let new = ada_side.unkept();
        ada_side.kept(&new);
        Ok(Talk {
            schema,
            root: root.public(),
            ada: ada_side,
            waiting,
        })
    }

    /// The next letter comes: it is joined, and what it brought is kept.
    fn arrive(&mut self) -> Result<(), ProdromeError> {
        let Some(text) = self.waiting.pop_front() else {
            return Ok(());
        };
        mark("exchange:start");
        self.ada.exchange([Letter::parse(&text)?], LIMIT)?;
        let new = self.ada.unkept();
        self.ada.kept(&new);
        mark("exchange:end");
        Ok(())
    }

    fn messages(&self) -> Result<BTreeMap<(i64, Hash), Message>, ProdromeError> {
        mark("by:start");
        let writes = self.ada.by(&self.root)?;
        mark("by:end");
        let mut said = BTreeMap::new();
        for write in writes {
            for slot in self.schema.registers() {
                if let Some(Datum::Text(words)) = write.event.written(slot) {
                    let at = instant_of(write.event.at()).and_utc().timestamp_millis();
                    let by = if write.event.actor().as_str() == "ada" {
                        By::Me(Reached::Saved)
                    } else {
                        By::Other("Bo".to_owned())
                    };
                    let message = Message {
                        by,
                        at: Moment(at),
                        words: words.clone(),
                    };
                    said.insert((at, write.name), message);
                }
            }
        }
        Ok(said)
    }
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
    type Model = Result<Talk, ProdromeError>;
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
            Ok(Err(error)) => return label(error.to_string()),
            Err(error) => return label(error.to_string()),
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
