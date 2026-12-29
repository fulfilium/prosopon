//! Two pages over one store of signed messages. This one is a talk of Ada and Bo as long as it is asked to be: Ada's copy
//! is on the page, and Bo's further messages wait as letters, of which a press takes the next one, as a socket would.
//! `web/e2e/talk-measure.ts` times it. The other is [`letters`], on which the two write to each other.
#![forbid(unsafe_code)]

pub mod letters;
pub mod pair;

use std::collections::VecDeque;

use chrono::DateTime;
use components::{
    Answered, Back, By, Go, Message, Reached, Tap, button, column, label, page, talk,
};
use prodrome::change::mk_change;
use prodrome::dag::Dag;
use prodrome::declared::{Declaration, Declared};
use prodrome::event::{Envelope, parse_event, seal_hash};
use prodrome::fpl::datetime_of;
use prodrome::sign::Secret;
use prodrome::snapshot::{Attestation, attest};
use prosopon::kept::{Given, Line, Thing};
use prosopon_store::people::{People, meet, person};
use prosopon_store::proof::{Signed, signed, signed_by};
use prosopon_store::run::Run;
use prosopon_store::shelf::{Recorded, Shelf};
use viewtree::optic::All;
use viewtree::replica::{Folds, Over, Store as _};
use viewtree::state::{Holder, Part};
use viewtree::{Node, Program};

use crate::pair::{Pair, Said, Side, vocabulary, words};

/// The letters that wait for a press.
const WAITING: usize = 20;

/// Ada's copy, and the letters of Bo that have not reached it. This page plays the devices of both, so it signs for them.
#[derive(Clone)]
pub struct Talk {
    secret: Secret,
    ada: Shelf<Said, Signed, People>,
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
    let by = if n.is_multiple_of(2) {
        Side::Ada
    } else {
        Side::Bo
    };
    let at = i64::try_from(sent(n)).map_err(words)?;
    let at = DateTime::from_timestamp_millis(at).ok_or("past the calendar")?;
    let at = datetime_of(at.naive_utc()).map_err(words)?;
    parse_event(schema, &Said::print(&message(n), at, by.actor())?).map_err(words)
}

/// The talk as [`Shelf::seal`] would have left it: each message a change that replaces nothing, with its writer's
/// signature, and a snapshot wherever the tips pass 32. `seal` reads the whole talk to find what a message replaces,
/// which is too slow to write thousands with.
fn written(
    schema: &Declaration,
    pair: &Pair,
    writers: [&Secret; 2],
    messages: usize,
) -> Result<Vec<Envelope<Declared>>, String> {
    let genesis = Envelope::<Declared>::Genesis(pair.start.clone());
    let start = seal_hash(&genesis);
    let mut first = vec![genesis];
    for writer in writers {
        first.extend(signed_by(writer, pair.keys()?));
    }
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
        let change = mk_change(start, Vec::new(), said(schema, n)?).map_err(words)?;
        let change = add(&mut held, Envelope::Change(change));
        let signed = writers[n % 2].sign_whole(&held, &change).map_err(words)?;
        add(&mut held, Envelope::Signed(signed));
        if held.tips().len() > 32
            && let Attestation::Fresh(snapshot) = attest(&held, start).map_err(words)?
        {
            add(&mut held, Envelope::Snapshot(snapshot));
        }
    }
    Ok(objects)
}

impl Talk {
    /// A talk of `messages`, with [`WAITING`] more of Bo's on their way.
    fn new(seeds: &[String; 2], [ada, bo]: [Run; 2], messages: usize) -> Result<Talk, String> {
        let [secret, bos] = seeds;
        let secret = Secret::new(secret).map_err(words)?;
        let bos = Secret::new(bos).map_err(words)?;
        let pair = Pair::new([secret.public(), bos.public()])?;
        let whole = written(&vocabulary()?, &pair, [&secret, &bos], messages)?;
        let mut ada_side = pair.shelf(Side::Ada, ada, whole.clone())?;
        let mut bo_side = pair.shelf(Side::Bo, bo, whole)?;
        // Ada then knows that Bo has the talk.
        meet((&mut ada_side, &secret), (&mut bo_side, &bos))?;
        let to_ada = person(pair.key(Side::Ada));
        let mut waiting = VecDeque::new();
        for n in (messages..).filter(|n| n % 2 == 1).take(WAITING) {
            bo_side.seal(&message(n), sent(n), Over::Screen(&bo_side.heads()?))?;
            bo_side.sign(&bos)?;
            let things = said_to(&bo_side, &to_ada, &bos)?;
            let took = things.clone();
            bo_side.join(&to_ada, &Line::Took { things: took })?;
            waiting.push_back(things);
        }
        let mut talk = Talk {
            secret,
            ada: ada_side,
            bo: person(pair.key(Side::Bo)),
            waiting,
        };
        talk.keep()?;
        Ok(talk)
    }

    fn keep(&mut self) -> Result<(), String> {
        let things = said_to(&self.ada, &Holder::Device, &self.secret)?;
        self.ada.join(&Holder::Device, &Line::Took { things })?;
        Ok(())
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

    fn messages(&self) -> Result<<Said as Part>::Value, String> {
        mark("by:start");
        let messages = Folds::<Said>::fold(&self.ada);
        mark("by:end");
        let messages = messages?.ok_or("this device holds a part of the talk")?;
        Ok(messages.value)
    }
}

/// How a message reads to Ada.
fn row(message: &pair::Message) -> Message {
    let by = match message.by {
        Side::Ada => By::Me(Reached::Saved),
        Side::Bo => By::Other(Side::Bo.name().to_owned()),
    };
    Message {
        by,
        at: message.at,
        said: message.words.clone(),
    }
}

/// What `shelf` has to say to `holder`, once `secret` has signed it.
fn said_to(
    shelf: &Shelf<Said, Signed, People>,
    holder: &Holder,
    secret: &Secret,
) -> Result<Vec<Thing>, String> {
    let letters = shelf.letters()?.remove(holder).into_iter().flatten();
    let things = letters.filter_map(|given| match given {
        Given::Root(root) => Some(Ok(root.thing)),
        Given::Replace { .. } => None,
        Given::Unsigned(unsigned) => Some(signed(&unsigned, secret)),
    });
    things.collect()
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
    /// The seeds of Ada's key and of Bo's, the names of the runs of the two copies, and how many messages the talk has.
    type Flags = ([String; 2], [Run; 2], usize);
    type Slot = viewtree::node::Never;
    type Sub = viewtree::node::Never;

    fn init((seeds, runs, messages): Self::Flags) -> (Self::Model, Vec<Self::Effect>) {
        (Talk::new(&seeds, runs, messages), Vec::new())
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
            |_, message, ()| row(message),
            |(_, name)| name.to_hex(),
            |_, Tap::Again| Msg::Said,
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

#[cfg(target_arch = "wasm32")]
viewtree::export_element!(LettersPage = viewtree::page::Paged<letters::Letters>);
