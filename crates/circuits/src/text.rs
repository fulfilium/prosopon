//! The text of a circuit: the equations of `docs/circuit-language.md`.
//!
//! There is an equation for each output, for each layer with a name, and for each layer but a constant that is used more
//! than once, which gets a name here when it has none. All others stand where they are used. So a loop always goes
//! through a name: the layer where one enters it is used from outside and from the loop.

use std::collections::btree_map::{BTreeMap, Entry};
use std::collections::{BTreeSet, HashMap};
use std::fmt;

use crate::circuit::{Circuit, ClockName, Faces, Table};
use crate::layer::{Id, Layer, Shape};
use crate::set::{Answers, Ask, Kind, Question, Set};

/// How closely a piece of text holds together. A piece stands in parentheses where a closer one is needed.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Close {
    /// It reaches to the end, as `if` does.
    Open,
    /// An operator of the set between its parts. A larger number holds closer.
    Operator(u8),
    /// `delay` and `latest`, before what they are applied to.
    Applied,
    /// A name, a call or a constant.
    Atom,
}

/// A text, with how closely it holds together.
pub type Piece = (Close, String);

/// What the text asks of an operation.
pub trait Written {
    /// `part` writes a part, where a piece as close as it says can stand.
    fn write(&self, part: &dyn Fn(Id, Close) -> String) -> Piece;
}

/// What the text asks of a kind.
pub trait Constant<S: Set> {
    /// Its name after an input or an output, or nothing for the kind that goes without saying.
    const NAME: &'static str;

    /// The text of a constant. Two that are not the same have two texts.
    fn constant(&self) -> Piece;
}

impl<S: Set> Constant<S> for bool {
    const NAME: &'static str = "truth";

    fn constant(&self) -> Piece {
        (Close::Atom, self.to_string())
    }
}

/// A set whose circuits have a text: each operation is [`Written`], and each kind has a [`Constant`].
pub trait Writes: for<'a> Answers<Define<'a>> + Answers<KindName> {
    /// The words of its operations and constants, which no signal can have as its name.
    const WORDS: &'static [&'static str];
}

/// The words of the core.
const WORDS: [&str; 9] = [
    "if", "then", "else", "n", "delay", "latest", "on", "true", "false",
];

struct Text<'a, S: Set> {
    table: &'a Table<S>,
    /// The clock that the text does not say.
    home: ClockName,
    names: BTreeMap<Id, String>,
    /// Each later name of a layer that has one.
    others: Vec<(Id, String)>,
    outputs: Vec<(Id, String)>,
    clocks: HashMap<ClockName, String>,
}

/// The definition of a layer.
pub struct Define<'a> {
    id: Id,
    names: &'a BTreeMap<Id, String>,
    part: &'a dyn Fn(Id, Close) -> String,
    /// `delay`, or `latest` with the clock of a part.
    since: &'a dyn Fn(Id) -> String,
}

impl<S: Set> Question<S> for Define<'_> {
    type Answer = Piece;
}

impl<S: Set, K: Kind<S> + Constant<S>> Ask<S, K> for Define<'_>
where
    K::Operation: Written,
{
    fn ask(self, layer: &Layer<S, K>) -> Piece {
        let part = self.part;
        match layer {
            Layer::Is(value) => value.constant(),
            Layer::Input => (Close::Atom, self.names[&self.id].clone()),
            Layer::Choose {
                when,
                then,
                otherwise,
            } => {
                // Any operator is closer than `if`.
                let (when, then) = (
                    part(when.id(), Close::Operator(0)),
                    part(then.id(), Close::Operator(0)),
                );
                let otherwise = part(otherwise.id(), Close::Open);
                (
                    Close::Open,
                    format!("if {when} then {then} else {otherwise}"),
                )
            }
            Layer::Earlier { first, of } => {
                let first = match first.constant() {
                    (Close::Atom, first) => first,
                    (Close::Open | Close::Operator(_) | Close::Applied, first) => {
                        format!("({first})")
                    }
                };
                let (since, of) = ((self.since)(of.id()), part(of.id(), Close::Atom));
                (Close::Applied, format!("{since} {first} {of}"))
            }
            Layer::Each(one) => (Close::Open, part(one.id(), Close::Open)),
            Layer::Operation(operation) => operation.write(part),
        }
    }
}

/// The name of the kind of a layer.
pub struct KindName;

impl<S: Set> Question<S> for KindName {
    type Answer = &'static str;
}

impl<S: Set, K: Kind<S> + Constant<S>> Ask<S, K> for KindName {
    fn ask(self, _: &Layer<S, K>) -> &'static str {
        K::NAME
    }
}

/// `name` with a `_` for what a name in an equation does not have.
fn word(name: &str) -> String {
    let start = if name.starts_with(char::is_alphabetic) {
        ""
    } else {
        "_"
    };
    let inner = name.replace(|c: char| !c.is_alphanumeric() && c != '_', "_");
    format!("{start}{inner}")
}

/// The names that are taken.
#[derive(Default)]
struct Taken(BTreeSet<String>);

impl Taken {
    /// `name`, or `name2`, `name3` and so on when it is taken.
    fn free(&mut self, name: &str) -> String {
        let mut free = name.to_owned();
        let mut n = 1;
        while !self.0.insert(free.clone()) {
            n += 1;
            free = format!("{name}{n}");
        }
        free
    }
}

impl<'a, S: Writes> Text<'a, S> {
    fn new<F: Faces<S>>(circuit: &'a Circuit<S, F>) -> Self {
        let mut text = Text {
            table: &circuit.table,
            home: F::clock(),
            names: BTreeMap::new(),
            others: vec![],
            outputs: vec![],
            clocks: HashMap::new(),
        };
        let mut clocks = Taken::default();
        for clock in [F::clock()]
            .into_iter()
            .chain(circuit.layers().map(|(_, node)| node.clock))
        {
            text.clocks
                .entry(clock)
                .or_insert_with(|| clocks.free(&clock.short()));
        }
        let mut taken = Taken(
            WORDS
                .iter()
                .chain(S::WORDS)
                .map(ToString::to_string)
                .collect(),
        );
        let mut inner = vec![];
        for (id, name) in &circuit.table.names {
            if circuit.table.is_input(*id) && !text.names.contains_key(id) {
                text.name(*id, name, &mut taken);
            } else {
                inner.push((id, name));
            }
        }
        for (id, name) in &circuit.outputs {
            let name = text.name(*id, name, &mut taken);
            text.outputs.push((*id, name));
        }
        for (id, name) in inner {
            text.name(*id, name, &mut taken);
        }
        for id in text.shared() {
            text.names.insert(id, taken.free("x"));
        }
        text
    }

    /// Calls the layer `id` by `name`, or by the next free one, and gives that.
    fn name(&mut self, id: Id, name: &str, taken: &mut Taken) -> String {
        let name = word(name);
        if self.names.get(&id) == Some(&name) {
            return name;
        }
        let name = taken.free(&name);
        match self.names.entry(id) {
            Entry::Vacant(first) => {
                first.insert(name.clone());
            }
            Entry::Occupied(_) => self.others.push((id, name.clone())),
        }
        name
    }

    /// The layers without a name that are used more than once by what the text shows, in the order of the table.
    fn shared(&self) -> Vec<Id> {
        let mut uses = BTreeMap::<Id, usize>::new();
        let mut open: Vec<Id> = self.names.keys().copied().collect();
        while let Some(id) = open.pop() {
            for part in self.table.node(id).parts() {
                let part = self.seen(part);
                let uses = uses.entry(part).or_default();
                *uses += 1;
                if *uses == 1 && !self.names.contains_key(&part) {
                    open.push(part);
                }
            }
        }
        uses.into_iter()
            .filter(|(id, uses)| {
                let constant = self.table.node(*id).shape() == Shape::Is;
                *uses > 1 && !self.names.contains_key(id) && !constant
            })
            .map(|(id, _)| id)
            .collect()
    }

    /// The layer that the text shows for `id`: one value for each place is written as that value.
    fn seen(&self, id: Id) -> Id {
        match self.table.node(id).shape() {
            Shape::Each(one) if !self.names.contains_key(&id) => self.seen(one),
            Shape::Each(_)
            | Shape::Is
            | Shape::Input
            | Shape::Choose { .. }
            | Shape::Earlier(_)
            | Shape::Operation => id,
        }
    }

    /// A use of the layer `id`, where a piece as close as `needed` can stand.
    fn part(&self, id: Id, needed: Close) -> String {
        let id = self.seen(id);
        if let Some(name) = self.names.get(&id) {
            format!("{name}{}", self.place(id))
        } else {
            let (close, text) = self.definition(id);
            if close < needed {
                format!("({text})")
            } else {
                text
            }
        }
    }

    fn definition(&self, id: Id) -> Piece {
        let node = self.table.node(id);
        let define = Define {
            id,
            names: &self.names,
            part: &|part, needed| self.part(part, needed),
            since: &|of| {
                let from = self.table.node(of).clock;
                if from == node.clock {
                    "delay".to_owned()
                } else {
                    format!("latest {}", self.clocks[&from])
                }
            },
        };
        S::answer(&node.layer, define)
    }

    /// `[n]` after the name of a layer that has places.
    fn place(&self, id: Id) -> &'static str {
        if self.table.node(id).places == 1 {
            ""
        } else {
            "[n]"
        }
    }

    /// ` on Frame`, for a layer that is not on the clock of the circuit.
    fn clock(&self, id: Id) -> String {
        let clock = self.table.node(id).clock;
        if clock == self.home {
            String::new()
        } else {
            format!(" on {}", self.clocks[&clock])
        }
    }

    /// An input or an output, as the first line has it: `cos[8]`, `mass: f64`.
    fn port(&self, id: Id, name: &str) -> String {
        let node = self.table.node(id);
        let places = if node.places == 1 {
            String::new()
        } else {
            format!("[{}]", node.places)
        };
        let kind = match S::answer(&node.layer, KindName) {
            "" => String::new(),
            kind => format!(": {kind}"),
        };
        format!("{name}{places}{kind}{}", self.clock(id))
    }
}

impl<S: Writes, F: Faces<S>> fmt::Display for Circuit<S, F> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = Text::new(self);
        let (inputs, defined): (Vec<_>, Vec<_>) = text
            .names
            .iter()
            .partition(|(id, _)| self.table.is_input(**id));
        let ports = |ports: &mut dyn Iterator<Item = (&Id, &String)>| {
            ports
                .map(|(id, name)| text.port(*id, name))
                .collect::<Vec<_>>()
                .join(", ")
        };
        let given = ports(&mut inputs.into_iter());
        let outputs = ports(&mut text.outputs.iter().map(|(id, name)| (id, name)));
        writeln!(
            f,
            "{}({given}) -> {}",
            self.name,
            if outputs.is_empty() { "()" } else { &outputs }
        )?;

        let equation = |id: Id, name: &str, is: String| {
            (format!("{name}{}{}", text.place(id), text.clock(id)), is)
        };
        let equations: Vec<_> = defined
            .into_iter()
            .map(|(id, name)| equation(*id, name, text.definition(*id).1))
            .chain(
                text.others
                    .iter()
                    .map(|(id, name)| equation(*id, name, text.part(*id, Close::Open))),
            )
            .collect();
        let widest = equations
            .iter()
            .map(|(name, _)| name.len())
            .max()
            .unwrap_or(0);
        equations
            .iter()
            .try_for_each(|(name, is)| writeln!(f, "  {name:widest$} = {is}"))
    }
}
