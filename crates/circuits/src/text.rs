//! The text of a circuit: the equations of `docs/circuit-language.md`.
//!
//! The circuit comes first and then each definition that the text calls, once, in the order in which it calls them. A call
//! that nothing hears is in no equation, so the text does not say it.
//!
//! There is an equation for each output, for each layer with a name, and for each layer but a constant that is used more
//! than once or along a map, which gets a name here when it has none. All others stand where they are used. So a loop always goes
//! through a name: the layer where one enters it is used from outside and from the loop. A call with several outputs is one
//! equation for all of them, so each that is used has a name. A call hears and gives all places of a signal at once, so
//! a signal with places has a name on both sides of a call, and stands there without its `[n]`.
//!
//! `x[key[n]]` is `x` for the run of the map `key` that has the place `n`, and `sum n in key: x[n]` has in its place `n` the
//! sum over that run. Each map that the equations name has a last line with the length of each run.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::collections::btree_map::{BTreeMap, Entry};
use std::fmt;

use crate::circuit::{Call, Circuit, ClockName, Definition, Faces, Table};
use crate::layer::{All, At, Id, Layer, Shape};
use crate::set::{Answers, Ask, Kind, Question, Set};
use crate::spans::Lengths;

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
    fn write(&self, parts: &Parts<'_>) -> Piece;
}

/// Writes the parts of an operation, each where a piece as close as it says can stand.
pub struct Parts<'a> {
    at: &'a dyn Fn(Id, Close) -> String,
    /// Which places a run has.
    run: &'a dyn Fn(&Lengths) -> String,
}

impl Parts<'_> {
    /// A part in the place `n`.
    #[must_use]
    pub fn at<K>(&self, part: At<K>, close: Close) -> String {
        (self.at)(part.id(), close)
    }

    /// A part in the places of a run: `n: x[n]`, or `n in key: x[n]` when there are several runs.
    #[must_use]
    pub fn all<K>(&self, part: &All<K>, close: Close) -> String {
        let run = (self.run)(part.runs());
        format!("{run}: {}", (self.at)(part.id(), close))
    }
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
const WORDS: [&str; 11] = [
    "if", "then", "else", "n", "in", "runs", "delay", "latest", "on", "true", "false",
];

/// Things that get a name where the text first says them, in that order.
struct Said<T> {
    taken: RefCell<Taken>,
    names: RefCell<Vec<(T, String)>>,
}

impl<T: Clone + PartialEq> Said<T> {
    fn new(taken: Taken) -> Self {
        Said {
            taken: RefCell::new(taken),
            names: RefCell::default(),
        }
    }

    /// The name of `it`, which is `name` when that is free.
    fn name(&self, it: T, name: &str) -> String {
        let mut names = self.names.borrow_mut();
        if let Some((_, name)) = names.iter().find(|(said, _)| *said == it) {
            return name.clone();
        }
        let name = self.taken.borrow_mut().free(name);
        names.push((it, name.clone()));
        name
    }

    /// The one that was said after `at` others.
    fn after(&self, at: usize) -> Option<(T, String)> {
        self.names.borrow().get(at).cloned()
    }
}

/// What the texts of a circuit and of its definitions share.
struct Book<'a, S: Set> {
    /// The clock that the text does not say.
    home: ClockName,
    clocks: Said<ClockName>,
    definitions: Said<&'a Definition<S>>,
}

impl<'a, S: Writes> Book<'a, S> {
    /// One that begins with `definition`.
    fn new(definition: &'a Definition<S>) -> Self {
        let book = Book {
            home: definition.home,
            clocks: Said::new(Taken::default()),
            definitions: Said::new(words::<S>()),
        };
        book.clock(book.home);
        book.definitions.name(definition, &word(&definition.name));
        book
    }
}

impl<S: Set> Book<'_, S> {
    fn clock(&self, clock: ClockName) -> String {
        self.clocks.name(clock, &clock.short())
    }
}

/// The text of a circuit or of one of its definitions.
struct Text<'a, S: Set> {
    book: &'a Book<'a, S>,
    table: &'a Table<S>,
    names: BTreeMap<Id, String>,
    /// Each later name of a layer that has one.
    others: Vec<(Id, String)>,
    outputs: Vec<(Id, String)>,
    maps: Said<Lengths>,
}

/// The definition of a layer.
pub struct Define<'a> {
    id: Id,
    names: &'a BTreeMap<Id, String>,
    parts: Parts<'a>,
    /// The part of an `each`, in the place that has the run of this one.
    along: &'a dyn Fn(Id, &Lengths) -> Piece,
    /// `delay`, or `latest` with the clock of a part.
    since: &'a dyn Fn(Id) -> String,
    call: &'a dyn Fn(usize) -> Piece,
}

impl<S: Set> Question<S> for Define<'_> {
    type Answer = Piece;
}

impl<S: Set, K: Kind<S> + Constant<S>> Ask<S, K> for Define<'_>
where
    K::Operation: Written,
{
    fn ask(self, layer: &Layer<S, K>) -> Piece {
        let part = self.parts.at;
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
            Layer::Each(one, runs) => (self.along)(one.id(), runs),
            Layer::Operation(operation) => operation.write(&self.parts),
            Layer::Output { call, output: _ } => (self.call)(*call),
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

/// The words that no name can be.
fn words<S: Writes>() -> Taken {
    let words = WORDS.iter().chain(S::WORDS);
    Taken(words.map(ToString::to_string).collect())
}

impl<'a, S: Writes> Text<'a, S> {
    fn new(book: &'a Book<'a, S>, definition: &'a Definition<S>) -> Self {
        let table = &definition.table;
        let mut text = Text {
            book,
            table,
            names: BTreeMap::new(),
            others: vec![],
            outputs: vec![],
            maps: Said::new(words::<S>()),
        };
        let mut inner = vec![];
        for (id, name) in &table.names {
            if table.is_input(*id) && !text.names.contains_key(id) {
                text.name(*id, name);
            } else {
                inner.push((id, name));
            }
        }
        for (id, name) in &definition.outputs {
            let name = text.name(*id, name);
            text.outputs.push((*id, name));
        }
        for (id, name) in inner {
            text.name(*id, name);
        }
        for id in text.shared() {
            let name = match table.node(id).shape() {
                Shape::Output { call, output } => &table.calls[call].definition.outputs[output].1,
                Shape::Is
                | Shape::Input
                | Shape::Choose { .. }
                | Shape::Earlier(_)
                | Shape::Each(..)
                | Shape::Operation => "x",
            };
            let name = text.maps.taken.get_mut().free(&word(name));
            text.names.insert(id, name);
        }
        text
    }

    /// Calls the layer `id` by `name`, or by the next free one, and gives that.
    fn name(&mut self, id: Id, name: &str) -> String {
        let name = word(name);
        if self.names.get(&id) == Some(&name) {
            return name;
        }
        let name = self.maps.taken.get_mut().free(&name);
        match self.names.entry(id) {
            Entry::Vacant(first) => {
                first.insert(name.clone());
            }
            Entry::Occupied(_) => self.others.push((id, name.clone())),
        }
        name
    }

    /// The layers without a name that need one, in the order of the table: those that are used more than once by what the
    /// text shows, each with places that one copy of a definition hears or gives or that is read along a map, and each that is
    /// used of a call with several outputs.
    fn shared(&self) -> Vec<Id> {
        let mut uses = BTreeMap::<Id, usize>::new();
        let mut open: Vec<Id> = self.names.keys().copied().collect();
        let mut called = BTreeSet::new();
        let many = |id: Id| self.table.node(id).places > 1;
        let mut whole = BTreeSet::new();
        while let Some(id) = open.pop() {
            let shape = self.table.node(id).shape();
            if let Shape::Each(one, _) = shape {
                whole.extend(Some(self.seen(one)).filter(|one| many(*one)));
            }
            if let Shape::Output { call, output: _ } = shape {
                // The text says once what a call hears, however many of its outputs are used.
                if !called.insert(call) {
                    continue;
                }
                let call = &self.table.calls[call];
                if call.places == 1 {
                    let inputs = call.inputs.iter().map(|input| self.seen(*input));
                    whole.extend(inputs.filter(|input| many(*input)));
                }
            }
            for part in self.table.parts(id) {
                let part = self.seen(part);
                let uses = uses.entry(part).or_default();
                *uses += 1;
                if *uses == 1 && !self.names.contains_key(&part) {
                    open.push(part);
                }
            }
        }
        let needs = |id: Id, uses: usize| match self.table.node(id).shape() {
            Shape::Is => false,
            Shape::Output { call, output: _ } => {
                let call = &self.table.calls[call];
                let gives_whole = call.places == 1 && many(id);
                uses > 1 || whole.contains(&id) || gives_whole || call.definition.outputs.len() > 1
            }
            Shape::Input
            | Shape::Choose { .. }
            | Shape::Earlier(_)
            | Shape::Each(..)
            | Shape::Operation => uses > 1 || whole.contains(&id),
        };
        uses.into_iter()
            .filter(|(id, uses)| !self.names.contains_key(id) && needs(*id, *uses))
            .map(|(id, _)| id)
            .collect()
    }

    /// The layer that the text shows for `id`: one value for each place is written as that value.
    fn seen(&self, id: Id) -> Id {
        match self.table.node(id).shape() {
            Shape::Each(one, runs) if runs.is_one() && !self.names.contains_key(&id) => {
                self.seen(one)
            }
            Shape::Each(..)
            | Shape::Is
            | Shape::Input
            | Shape::Choose { .. }
            | Shape::Earlier(_)
            | Shape::Operation
            | Shape::Output { .. } => id,
        }
    }

    /// A use of the layer `id`, where a piece as close as `needed` can stand.
    fn part(&self, id: Id, needed: Close) -> String {
        let (close, text) = self.piece(id);
        if close < needed {
            format!("({text})")
        } else {
            text
        }
    }

    /// The name of the layer `id` with its place, or its definition when it has none.
    fn piece(&self, id: Id) -> Piece {
        let id = self.seen(id);
        match self.names.get(&id) {
            Some(name) => (Close::Atom, format!("{name}{}", self.place(id))),
            None => self.definition(id),
        }
    }

    fn definition(&self, id: Id) -> Piece {
        let node = self.table.node(id);
        let define = Define {
            id,
            names: &self.names,
            parts: Parts {
                at: &|part, needed| self.part(part, needed),
                run: &|runs| {
                    if runs.is_one() {
                        "n".to_owned()
                    } else {
                        format!("n in {}", self.map(runs))
                    }
                },
            },
            along: &|one, runs| match self.names.get(&self.seen(one)) {
                Some(name) if !runs.is_one() && !self.place(self.seen(one)).is_empty() => {
                    (Close::Atom, format!("{name}[{}[n]]", self.map(runs)))
                }
                _ => self.piece(one),
            },
            since: &|of| {
                let from = self.table.node(of).clock;
                if from == node.clock {
                    "delay".to_owned()
                } else {
                    format!("latest {}", self.book.clock(from))
                }
            },
            call: &|call| self.call(call),
        };
        S::answer(&node.layer, define)
    }

    /// The name of a map.
    fn map(&self, runs: &Lengths) -> String {
        self.maps.name(runs.clone(), &word(runs.name))
    }

    /// A call: `f(a, b)`, with each of `a` and `b` in all its places, or `f(a[n], b[n])` for the copy in the place `n`.
    fn call(&self, call: usize) -> Piece {
        let Call {
            definition,
            places,
            first: _,
            inputs,
        } = &self.table.calls[call];
        let name = self
            .book
            .definitions
            .name(definition, &word(&definition.name));
        let given: Vec<_> = inputs
            .iter()
            .map(|input| match (places, self.names.get(&self.seen(*input))) {
                (1, Some(whole)) => whole.clone(),
                _ => self.part(*input, Close::Open),
            })
            .collect();
        (Close::Atom, format!("{name}({})", given.join(", ")))
    }

    /// The left side of the equation of the layer `id`, which is called `name`. The first output of a call that has a name
    /// brings all of them, and the others have no equation.
    fn left(&self, id: Id, name: &str) -> Option<String> {
        match self.table.node(id).shape() {
            Shape::Output { call, output: _ } => {
                let call = &self.table.calls[call];
                let place = |id| if call.places == 1 { "" } else { self.place(id) };
                let mut named = call.outputs().filter(|id| self.names.contains_key(id));
                (named.next() == Some(id)).then(|| {
                    let name = |id: Id| match self.names.get(&id) {
                        Some(name) => format!("{name}{}{}", place(id), self.clock(id)),
                        None => "_".to_owned(),
                    };
                    call.outputs().map(name).collect::<Vec<_>>().join(", ")
                })
            }
            Shape::Is
            | Shape::Input
            | Shape::Choose { .. }
            | Shape::Earlier(_)
            | Shape::Each(..)
            | Shape::Operation => Some(format!("{name}{}{}", self.place(id), self.clock(id))),
        }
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
        if clock == self.book.home {
            String::new()
        } else {
            format!(" on {}", self.book.clock(clock))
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

/// The equations of a circuit, and after them those of each definition that they call, and that those call.
impl<S: Writes, F: Faces<S>> fmt::Display for Circuit<S, F> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let book = Book::new(&self.definition);
        // A text says definitions that come later in the list, so the list grows while it is written.
        for at in 0.. {
            let Some((definition, name)) = book.definitions.after(at) else {
                break;
            };
            if at > 0 {
                writeln!(f)?;
            }
            Text::new(&book, definition).write(&name, f)?;
        }
        Ok(())
    }
}

impl<S: Writes> Definition<S> {
    /// Its own equations as text, without those of the definitions that it calls. The text of a [`Circuit`] is made of its
    /// equations and those of each definition that they call, and that those call, each once, with an empty line between
    /// them. What the circuit's text says of a definition may differ from what this gives. Each text leaves out one clock,
    /// which here is the definition's own and there the circuit's, so on two clocks the two may say different ones. And
    /// each text gives names of its own: where two definitions or two clocks have names that are written the same, or a
    /// definition has a word of the language, the two may call it otherwise.
    #[must_use]
    pub fn equations(&self) -> String {
        let book = Book::new(self);
        fmt::from_fn(|f| Text::new(&book, self).write(&word(&self.name), f)).to_string()
    }

    /// The layers that have a name in the [equations](Definition::equations), each with the name that its uses there have.
    #[must_use]
    pub fn names(&self) -> BTreeMap<Id, String> {
        Text::new(&Book::new(self), self).names
    }
}

impl<S: Writes> Text<'_, S> {
    fn write(&self, name: &str, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (inputs, defined): (Vec<_>, Vec<_>) = self
            .names
            .iter()
            .partition(|(id, _)| self.table.is_input(**id));
        let ports = |ports: &mut dyn Iterator<Item = (&Id, &String)>| {
            ports
                .map(|(id, name)| self.port(*id, name))
                .collect::<Vec<_>>()
                .join(", ")
        };
        let given = ports(&mut inputs.into_iter());
        let outputs = ports(&mut self.outputs.iter().map(|(id, name)| (id, name)));
        let outputs = if outputs.is_empty() { "()" } else { &outputs };
        writeln!(f, "{name}({given}) -> {outputs}")?;

        let equations = defined.into_iter().filter_map(|(id, name)| {
            let left = self.left(*id, name)?;
            Some((left, self.definition(*id).1))
        });
        let again = self.others.iter().map(|(id, name)| {
            let left = format!("{name}{}{}", self.place(*id), self.clock(*id));
            (left, self.part(*id, Close::Open))
        });
        let mut equations: Vec<_> = equations.chain(again).collect();
        // The equations are written, so each map that they name has its name.
        for (runs, name) in &*self.maps.names.borrow() {
            let lengths: Vec<_> = runs.lengths().collect();
            let alike = lengths.chunk_by(PartialEq::eq).map(|alike| match alike {
                [length] => length.to_string(),
                alike => format!("{} ({})", alike[0], alike.len()),
            });
            let alike = alike.collect::<Vec<_>>().join(", ");
            equations.push((name.clone(), format!("runs {alike}")));
        }
        let widest = equations.iter().map(|(name, _)| name.len()).max();
        let widest = widest.unwrap_or(0);
        equations
            .iter()
            .try_for_each(|(name, is)| writeln!(f, "  {name:widest$} = {is}"))
    }
}
