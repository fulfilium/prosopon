//! The text of a circuit: the equations of `docs/circuit-language.md`.
//!
//! There is an equation for each output, for each layer with a name, and for each layer but a constant that is used more
//! than once, which gets a name here when it has none. All others stand where they are used. So a loop always goes through a name: the
//! layer where one enters it is used from outside and from the loop.

use std::collections::btree_map::{BTreeMap, Entry};
use std::collections::{BTreeSet, HashMap};
use std::fmt;

use crate::circuit::{Circuit, ClockName, Faces, Node};
use crate::layer::{Comparison, Id, Kind, Layer, Narrow, Number, Operation, Term, Truth, Wide};

/// How closely a piece of text holds together. A piece stands in parentheses where a closer one is needed.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Close {
    /// `if` and `sum`, which reach to the end.
    Open,
    Comparison,
    Sum,
    Product,
    Earlier,
    Atom,
}

struct Text<'a, F: Faces> {
    circuit: &'a Circuit<F>,
    names: BTreeMap<Id, String>,
    /// Each later name of a layer that has one.
    others: Vec<(Id, String)>,
    outputs: Vec<(Id, String)>,
    clocks: HashMap<ClockName, String>,
}

/// What a name cannot be, because the text says something else with it.
const WORDS: [&str; 18] = [
    "if", "then", "else", "sum", "n", "delay", "latest", "on", "sqrt", "wide", "narrow", "floor",
    "exponent", "scale", "inf", "NaN", "true", "false",
];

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

impl<'a, F: Faces> Text<'a, F> {
    fn new(circuit: &'a Circuit<F>) -> Self {
        let mut text = Text {
            circuit,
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
        let mut taken = Taken(WORDS.map(str::to_owned).into());
        let mut inner = vec![];
        for (id, name) in &circuit.table.names {
            if is_input(circuit, *id) && !text.names.contains_key(id) {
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
            for part in self.circuit.layer(id).layer.parts() {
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
                let constant = matches!(self.circuit.layer(*id).layer.term(), Some(Term::Is(())));
                *uses > 1 && !self.names.contains_key(id) && !constant
            })
            .map(|(id, _)| id)
            .collect()
    }

    /// The layer that the text shows for `id`: one value for each place is written as that value.
    fn seen(&self, id: Id) -> Id {
        match self.circuit.layer(id).layer.term() {
            Some(Term::Each(one)) if !self.names.contains_key(&id) => self.seen(one),
            Some(_) | None => id,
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

    fn definition(&self, id: Id) -> (Close, String) {
        let call = |name: &str, x| {
            (
                Close::Atom,
                format!("{name}({})", self.part(x, Close::Open)),
            )
        };
        match self.circuit.layer(id).layer.read(|id| id) {
            Layer::Narrow(narrow) => match narrow {
                Narrow::Number(number) => self.number(id, number),
                Narrow::OfWide(x) => call("narrow", x),
            },
            Layer::Wide(wide) => match wide {
                Wide::Number(number) => self.number(id, number),
                Wide::OfNarrow(x) => call("wide", x),
                Wide::Floor(x) => call("floor", x),
                Wide::Exponent(x) => call("exponent", x),
                Wide::Scale(x, n) => {
                    let (x, n) = (self.part(x, Close::Open), self.part(n, Close::Open));
                    (Close::Atom, format!("scale({x}, {n})"))
                }
            },
            Layer::Truth(truth) => match truth {
                Truth::Term(term) => self.term(id, term),
                Truth::Narrow(comparison, x, y) | Truth::Wide(comparison, x, y) => {
                    let sign = match comparison {
                        Comparison::Below => "<",
                        Comparison::Above => ">",
                    };
                    let (x, y) = (self.part(x, Close::Sum), self.part(y, Close::Sum));
                    (Close::Comparison, format!("{x} {sign} {y}"))
                }
            },
        }
    }

    fn number<K: Kind>(&self, id: Id, number: Number<K, Id, Id>) -> (Close, String) {
        match number {
            Number::Term(term) => self.term(id, term),
            Number::Operation(operation, x, y) => {
                let (sign, close, right) = match operation {
                    Operation::Add => ("+", Close::Sum, Close::Product),
                    Operation::Subtract => ("-", Close::Sum, Close::Product),
                    Operation::Multiply => ("*", Close::Product, Close::Earlier),
                    Operation::Divide => ("/", Close::Product, Close::Earlier),
                };
                (
                    close,
                    format!("{} {sign} {}", self.part(x, close), self.part(y, right)),
                )
            }
            Number::Root(x) => (Close::Atom, format!("sqrt({})", self.part(x, Close::Open))),
            Number::Sum(x) => (Close::Open, format!("sum n: {}", self.part(x, Close::Open))),
        }
    }

    fn term<K: Kind>(&self, id: Id, term: Term<K, Id, Id>) -> (Close, String) {
        match term {
            Term::Is(value) => constant(value),
            Term::Input => (Close::Atom, self.names[&id].clone()),
            Term::Choose {
                when,
                then,
                otherwise,
            } => {
                let (when, then) = (
                    self.part(when, Close::Comparison),
                    self.part(then, Close::Comparison),
                );
                let otherwise = self.part(otherwise, Close::Open);
                (
                    Close::Open,
                    format!("if {when} then {then} else {otherwise}"),
                )
            }
            Term::Earlier { first, of } => {
                let first = match constant(first) {
                    (Close::Atom, first) => first,
                    (_, first) => format!("({first})"),
                };
                let from = self.circuit.layer(of).clock;
                let of = self.part(of, Close::Atom);
                (
                    Close::Earlier,
                    if from == self.circuit.layer(id).clock {
                        format!("delay {first} {of}")
                    } else {
                        format!("latest {} {first} {of}", self.clocks[&from])
                    },
                )
            }
            Term::Each(one) => (Close::Open, self.part(one, Close::Open)),
        }
    }

    /// `[n]` after the name of a layer that has places.
    fn place(&self, id: Id) -> &'static str {
        if self.circuit.layer(id).places == 1 {
            ""
        } else {
            "[n]"
        }
    }

    /// ` on Frame`, for a layer that is not on the clock of the circuit.
    fn clock(&self, id: Id) -> String {
        let clock = self.circuit.layer(id).clock;
        if clock == F::clock() {
            String::new()
        } else {
            format!(" on {}", self.clocks[&clock])
        }
    }

    /// An input or an output, as the first line has it: `cos[8]`, `mass: f64`.
    fn port(&self, id: Id, name: &str) -> String {
        let Node { places, layer, .. } = *self.circuit.layer(id);
        let places = if places == 1 {
            String::new()
        } else {
            format!("[{places}]")
        };
        let kind = match layer {
            Layer::Narrow(_) => "",
            Layer::Wide(_) => ": f64",
            Layer::Truth(_) => ": truth",
        };
        format!("{name}{places}{kind}{}", self.clock(id))
    }
}

fn is_input<F: Faces>(circuit: &Circuit<F>, id: Id) -> bool {
    matches!(circuit.layer(id).layer.term(), Some(Term::Input))
}

/// A number as short as it can be and still the same.
fn constant<K: Kind>(value: K) -> (Close, String) {
    let text = format!("{value:?}");
    let text = text.strip_suffix(".0").unwrap_or(&text);
    let close = if text.starts_with('-') {
        Close::Sum
    } else {
        Close::Atom
    };
    (close, text.to_owned())
}

impl<F: Faces> fmt::Display for Circuit<F> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = Text::new(self);
        let (inputs, defined): (Vec<_>, Vec<_>) =
            text.names.iter().partition(|(id, _)| is_input(self, **id));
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
