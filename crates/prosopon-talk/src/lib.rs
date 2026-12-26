//! Two pages over one store of signed messages. This one is a talk of Ada and Bo as long as it is asked to be: Ada's copy
//! is on the page, and Bo's further messages wait as letters, of which a press takes the next one, as a socket would.
//! `web/e2e/talk-measure.ts` times it. The other is [`letters`], on which the two write to each other.
#![forbid(unsafe_code)]

pub mod letters;
pub mod pair;

use std::collections::{BTreeMap, VecDeque};

use components::{Answered, Back, By, Go, Message, Reached, button, column, label, page, talk};
use prodrome::change::mk_change;
use prodrome::dag::Dag;
use prodrome::declared::{Declaration, Declared};
use prodrome::event::{Envelope, Hash, seal_hash};
use prodrome::exchange::Letter;
use prodrome::literal::ProdromeError;
use prodrome::sign::{PublicKey, Secret};
use prodrome::snapshot::{Attestation, attest};
use prosopon_store::signed::Shelf;
use viewtree::optic::All;
use viewtree::{Node, Program};

use crate::pair::{Pair, Said, Side, said};

/// The letters that wait for a press.
const WAITING: usize = 20;

/// The most bytes of prints a letter of the setup carries: the whole talk.
const ALL: usize = usize::MAX;

/// What one letter carries at most, as a page asks it.
pub(crate) const LIMIT: usize = 64 << 10;

/// Ada's copy, and the letters of Bo that have not reached it.
#[derive(Clone)]
pub struct Talk {
    schema: Declaration,
    root: PublicKey,
    ada: Shelf<Declared>,
    waiting: VecDeque<String>,
}

/// Message `n` of the talk. Ada writes the even ones and Bo the odd ones.
fn numbered(schema: &Declaration, n: usize) -> Result<Declared, ProdromeError> {
    let by = if n.is_multiple_of(2) {
        Side::Ada
    } else {
        Side::Bo
    };
    // A message a second, from a day that the figures do not depend on.
    let at = 1_800_000_000_000 + 1000 * i64::try_from(n).unwrap_or(i64::MAX / 2000);
    let words = format!("Message {n}: shall we meet by the river on Saturday?");
    said(schema, &n.to_string(), at, by, &words)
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
        let change = mk_change(genesis, Vec::new(), numbered(schema, n)?)?;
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
    fn new(seeds: &[String; 3], messages: usize) -> Result<Talk, ProdromeError> {
        let pair = Pair::new(seeds)?;
        let talk = written(
            &pair.schema,
            pair.first.clone(),
            pair.genesis(),
            [Side::Ada, Side::Bo].map(|side| pair.secret(side)),
            messages,
        )?;
        let mut ada_side = pair.shelf(Side::Ada, talk.clone());
        let mut bo_side = pair.shelf(Side::Bo, talk);
        // Each says what it has, until neither owes the other: Ada then knows that Bo has the talk.
        let (mut from, mut to) = (&mut ada_side, &mut bo_side);
        let mut carried = from.greet(ALL)?;
        while let Some(letter) = carried.into_values().next() {
            carried = to.exchange([Letter::parse(&letter.print())?], ALL)?;
            std::mem::swap(&mut from, &mut to);
        }
        let to_ada = pair.secret(Side::Ada).public();
        let mut waiting = VecDeque::new();
        for n in (messages..).filter(|n| n % 2 == 1).take(WAITING) {
            let written = bo_side.seal(numbered(&pair.schema, n)?)?;
            let letter = bo_side
                .tell(&written)?
                .remove(&to_ada)
                .ok_or_else(|| ProdromeError::invalid("no letter for Ada"))?;
            waiting.push_back(letter.print());
        }
        let new = ada_side.unkept();
        ada_side.kept(&new);
        Ok(Talk {
            schema: pair.schema,
            root: pair.root,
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
        let messages = pair::messages(&self.schema, &self.root, &self.ada);
        mark("by:end");
        let drawn = |said: Said| Message {
            by: match said.by {
                Side::Ada => By::Me(Reached::Saved),
                Side::Bo => By::Other(Side::Bo.name().to_owned()),
            },
            at: said.at,
            words: said.words,
        };
        Ok(messages?
            .into_iter()
            .map(|(place, said)| (place, drawn(said)))
            .collect())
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

#[cfg(target_arch = "wasm32")]
viewtree::export_element!(LettersPage = letters::Letters);
