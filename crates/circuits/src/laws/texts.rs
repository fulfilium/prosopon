//! A second set, of texts, for the laws of the core: its kind is not a number and not `Copy`, and `after` hears its parts
//! in an order. It says all that a use has to say.

use std::collections::BTreeSet;
use std::hash::Hash;

use clocked::Clock;
use proptest::prelude::*;

use super::grow::{self, Another, Calls, Drawn, Frame, Grows, Shelves, Sound, Tape, Told};
use super::meaning::{Meant, There};
use crate::circuit::{Circuit, Definition, On};
use crate::layer::{All, At, Id, Shape, To};
use crate::readings::Counted;
use crate::run::{Does, Here};
use crate::set::{Kind, Operation};
use crate::signal::{Given, Sheet, Signal, choose, delay, latest};
use crate::spans::Spans;
use crate::text::{Close, Constant, Parts, Piece, Writes, Written};

/// Texts, which are put after each other.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Texts;

crate::kinds! {
    Texts, truths from Empty;
    Text: String,
}

/// A text has no more characters than this, so that one that a loop doubles at each tick stays small.
const LONGEST: usize = 32;

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Put {
    /// The first text put after the second.
    After(At<String>, At<String>),
    /// A run of places, one after the other.
    Joined(All<String>),
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Empty(At<String>);

impl Kind<Texts> for String {
    type Operation = Put;

    fn same(&self) -> impl Eq + Hash {
        self
    }
}

impl Operation for Put {
    fn moved(&self, to: &To<'_>) -> Self {
        match self {
            Put::After(x, y) => Put::After(x.moved(to), y.moved(to)),
            Put::Joined(x) => Put::Joined(x.moved(to)),
        }
    }
}

impl Operation for Empty {
    fn moved(&self, to: &To<'_>) -> Self {
        Empty(self.0.moved(to))
    }
}

impl Does<Texts, String> for Put {
    fn run(&self, here: &Here<'_, Texts>) -> String {
        let mut text = match self {
            Put::After(x, y) => format!("{}{}", here.at(*y), here.at(*x)),
            Put::Joined(x) => here.all(x).concat(),
        };
        if let Some((end, _)) = text.char_indices().nth(LONGEST) {
            text.truncate(end);
        }
        text
    }
}

impl Does<Texts, bool> for Empty {
    fn run(&self, here: &Here<'_, Texts>) -> bool {
        here.at(self.0).is_empty()
    }
}

const AFTER: Close = Close::Operator(1);

impl Writes for Texts {
    const WORDS: &'static [&'static str] = &["after", "joined", "empty"];
}

impl Constant<Texts> for String {
    const NAME: &'static str = "";

    fn constant(&self) -> Piece {
        (Close::Atom, format!("{self:?}"))
    }
}

impl Written for Put {
    fn write(&self, parts: &Parts<'_>) -> Piece {
        match self {
            Put::After(x, y) => (
                AFTER,
                format!(
                    "{} after {}",
                    parts.at(*x, AFTER),
                    parts.at(*y, Close::Applied)
                ),
            ),
            Put::Joined(x) => (Close::Open, format!("joined {}", parts.all(x, Close::Open))),
        }
    }
}

impl Written for Empty {
    fn write(&self, parts: &Parts<'_>) -> Piece {
        (
            Close::Atom,
            format!("empty({})", parts.at(self.0, Close::Open)),
        )
    }
}

impl Counted for Put {
    fn count(&self, places: usize) -> usize {
        match self {
            Put::After(..) => places,
            Put::Joined(x) => x.joins(places),
        }
    }
}

impl Counted for Empty {
    fn count(&self, places: usize) -> usize {
        places
    }
}

type Text<'p, C, const N: usize = 1> = Signal<'p, Texts, C, String, N>;

trait Texting<'p, C, const N: usize> {
    fn after(self, first: impl Given<'p, Texts, C, String, N>) -> Self;
    fn empty(self) -> Signal<'p, Texts, C, bool, N>;
    fn joined<const FEW: usize>(self, runs: &Spans<N, FEW>) -> Text<'p, C, FEW>;
}

impl<'p, C: Clock, const N: usize> Texting<'p, C, N> for Text<'p, C, N> {
    fn after(self, first: impl Given<'p, Texts, C, String, N>) -> Self {
        self.with(first, Put::After)
    }

    fn empty(self) -> Signal<'p, Texts, C, bool, N> {
        self.apply(Empty)
    }

    fn joined<const FEW: usize>(self, runs: &Spans<N, FEW>) -> Text<'p, C, FEW> {
        self.across(runs, Put::Joined)
    }
}

impl Drawn<Texts> for String {
    fn told(&self) -> Told {
        self.as_bytes().to_vec()
    }

    fn edges() -> Vec<Self> {
        ["", "é", "\"", " ", "abcdefghijklmnopqrstuvwxyzabcdef"]
            .map(str::to_owned)
            .to_vec()
    }

    fn plain(choice: usize) -> Self {
        ["", "a", "b", "ab", "ba", "c"][choice % 6].to_owned()
    }

    fn shelf<'a, 'p, C, const N: usize>(
        shelves: &'a mut Shelves<'p, Texts, C, N>,
    ) -> &'a mut Vec<Text<'p, C, N>> {
        &mut shelves.value
    }

    fn test<'p, C: Clock, const N: usize>(
        x: Text<'p, C, N>,
        _: Text<'p, C, N>,
    ) -> Signal<'p, Texts, C, bool, N> {
        x.empty()
    }
}

impl Grows for Texts {
    type Value = String;
    type Other = bool;

    fn operation<'p, C: Clock, const N: usize>(
        shelves: &mut Shelves<'p, Self, C, N>,
        sheet: Sheet<'p, Self>,
        tape: &mut Tape<'_>,
    ) {
        let x: Text<'p, C, N> = shelves.pick(sheet, tape);
        if tape.below(3) == 0 {
            shelves.put(x.empty());
        } else {
            let first = shelves.pick::<String>(sheet, tape);
            shelves.put(x.after(first));
        }
    }

    fn across<'p, C: Clock, const MANY: usize, const FEW: usize>(
        few: &mut Shelves<'p, Self, C, FEW>,
        many: &mut Shelves<'p, Self, C, MANY>,
        runs: &Spans<MANY, FEW>,
        sheet: Sheet<'p, Self>,
        tape: &mut Tape<'_>,
    ) {
        few.put(many.pick::<String>(sheet, tape).joined(runs));
    }
}

impl Another for Put {
    fn another(&self) -> Self {
        match self {
            Put::After(x, y) => Put::After(*y, *x),
            Put::Joined(x) => Put::Joined(x.another()),
        }
    }
}

impl Another for Empty {
    fn another(&self) -> Self {
        self.clone()
    }
}

/// The characters of `texts` in their order, and an operation between each two of them.
fn together(texts: &[String], there: &There<'_, Texts>) -> String {
    there.did(texts.len().saturating_sub(1));
    let characters = texts.iter().flat_map(|text| text.chars());
    characters.take(LONGEST).collect()
}

impl Meant<Texts, String> for Put {
    fn meant(&self, there: &There<'_, Texts>) -> String {
        match self {
            Put::After(x, y) => together(&[there.at(*y), there.at(*x)], there),
            Put::Joined(x) => together(&there.all(x), there),
        }
    }
}

impl Meant<Texts, bool> for Empty {
    fn meant(&self, there: &There<'_, Texts>) -> bool {
        there.did(1);
        there.at(self.0).is_empty()
    }
}

/// Every construct of the core, with the operations of this set in it.
#[test]
fn a_circuit_of_texts_is_written_as_equations() {
    type Desk = (
        On<Sound, ([String; 3], bool), (String, String)>,
        On<Frame, String, bool>,
    );
    let desk = Circuit::<Texts, Desk>::new(
        "desk",
        ((("letters", "stop"), ("line", "page")), ("title", "blank")),
        |p, ((letters, stop), title)| {
            let word = letters
                .after(stop_mark(stop).each())
                .joined(&Spans::whole());
            p.feedback(delay(String::new()), |page| {
                let line = word.after(latest("untitled".to_owned()).of(title));
                let more = choose(stop, page, line.after(page));
                (more, ((line, more), title.empty()))
            })
        },
    );
    assert_eq!(
        desk.to_string(),
        r#"desk(letters[3], stop: truth, title on Frame) -> line, page, blank: truth on Frame
  x              = delay "" page
  line           = (joined n: letters[n] after (if stop then "." else "")) after latest Frame "untitled" title
  page           = if stop then x else line after x
  blank on Frame = empty(title)
"#
    );
}

fn stop_mark<C: Clock>(stop: Signal<'_, Texts, C, bool>) -> Text<'_, C> {
    choose(stop, ".".to_owned(), String::new())
}

/// Puts in `all`, each once, `definition` and those whose calls its text says, and theirs: a text says a call that an
/// output or a named layer hears.
fn said<'a, S: Writes>(definition: &'a Definition<S>, all: &mut Vec<&'a Definition<S>>) {
    if all.contains(&definition) {
        return;
    }
    all.push(definition);
    let mut open: Vec<Id> = definition.names().into_keys().collect();
    let mut heard = BTreeSet::new();
    while let Some(id) = open.pop() {
        if heard.insert(id) {
            if let Shape::Output { call, output: _ } = definition.layer(id).shape() {
                said(&definition.calls()[call].definition, all);
            }
            open.extend(definition.parts(id));
        }
    }
}

/// On one clock, the text of a circuit is the equations of the definitions that it says. In these circuits, those with
/// other equations have other names.
pub fn a_text_is_the_equations_of_what_it_calls<S: Grows>(
    tape: &[u32],
) -> Result<(), TestCaseError> {
    let circuit = grow::one::<S>(&mut Tape::new(tape), Calls::Kept);
    let mut definitions = vec![];
    said(&circuit, &mut definitions);
    let mut equations: Vec<String> = definitions.iter().map(|one| one.equations()).collect();
    // With one more line end, each definition ends with the empty line that stands between two.
    let text = format!("{circuit}\n");
    let blocks = text.split_inclusive("\n\n");
    let mut blocks: Vec<&str> = blocks.map(|block| &block[..block.len() - 1]).collect();
    equations.sort();
    blocks.sort_unstable();
    prop_assert_eq!(blocks, equations, "{}", circuit);
    Ok(())
}
