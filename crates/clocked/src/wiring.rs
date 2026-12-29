//! A machine's description: its equations with each part's inside forgotten. The parts stand by name, each says which
//! wires it hears, and a small part says how late it answers each of its inputs. No part hears one that stands below it,
//! so [`Wiring::delay`] is one pass from the top to the bottom in (min, +): delays add along a path, and where paths
//! meet the least counts. [`laws::delay_is_as_described`](crate::laws::delay_is_as_described) holds it to the machine.

use std::any::type_name;
use std::fmt;
use std::ops::Add;

use crate::Machine;

/// What a part that nobody hears may give: nothing. A struct that derives its wiring asks it of each such part.
#[doc(hidden)]
#[diagnostic::on_unimplemented(
    message = "nobody hears this part, and it gives a `{Self}`",
    label = "name it in the `from(..)` of a field below, or in `out`"
)]
pub trait Unheard {}

impl Unheard for () {}

#[doc(hidden)]
pub fn unheard<T: Unheard>(_: T) {}

/// How many ticks pass before a change of an input can be heard in an output. The order puts `Never` above every count,
/// so `min` is the choice between two paths.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Delay {
    After(u64),
    Never,
}

/// One part after another: the delays add.
impl Add for Delay {
    type Output = Delay;
    fn add(self, after: Delay) -> Delay {
        match (self, after) {
            (Delay::After(a), Delay::After(b)) => Delay::After(a.saturating_add(b)),
            (Delay::Never, _) | (_, Delay::Never) => Delay::Never,
        }
    }
}

/// A wire inside a machine: its one input, one of its several inputs, or what a part of it gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wire {
    Input,
    InputAt(usize),
    Part(usize),
}

/// What a part hears of the machine that holds it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Hears {
    /// The machine's inputs, each as the input of the same place.
    Same,
    /// One input, made of these wires.
    One(Vec<Wire>),
    /// One input for each entry, made of its wires.
    Each(Vec<Vec<Wire>>),
}

/// How late a part written by hand answers what it hears.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answers {
    /// Every input after the same delay.
    All(Delay),
    /// Each input after its own, in order. An input that has no entry is not heard.
    Each(Vec<Delay>),
}

/// What is inside a described machine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Inside {
    /// A box: nothing to see but how late it answers.
    Part(Answers),
    /// Parts, the names of the machine's inputs, and the wires that its output is made of.
    Parts {
        inputs: Vec<String>,
        parts: Vec<Placed>,
        out: Vec<Wire>,
    },
}

/// A part in its place: its name there, what it hears, and its own description.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Placed {
    pub name: String,
    pub hears: Hears,
    pub wiring: Wiring,
}

/// A machine described: the name of its type and of its clock, and what is inside. It is plain data.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wiring {
    pub name: String,
    pub clock: String,
    pub inside: Inside,
}

impl Wiring {
    fn of<M: Machine + ?Sized>(inside: Inside) -> Wiring {
        Wiring {
            name: short(type_name::<M>()),
            clock: short(type_name::<M::Clock>()),
            inside,
        }
    }

    /// The box that `M` is.
    #[must_use]
    pub fn part<M: Machine + ?Sized>(answers: Answers) -> Wiring {
        Self::of::<M>(Inside::Part(answers))
    }

    /// `M` as its parts: a part hears the inputs and the parts that stand before it.
    #[must_use]
    pub fn parts<M: Machine + ?Sized>(
        inputs: &[&str],
        parts: Vec<Placed>,
        out: Vec<Wire>,
    ) -> Wiring {
        Self::of::<M>(Inside::Parts {
            inputs: inputs.iter().map(ToString::to_string).collect(),
            parts,
            out,
        })
    }

    /// `M` as a router over the parts it holds: its input says which of them is heard, so the output hears each part
    /// and, at once, the input.
    #[must_use]
    pub fn routed<M: Machine + ?Sized>(held: impl IntoIterator<Item = (String, Wiring)>) -> Wiring {
        let parts: Vec<Placed> = held
            .into_iter()
            .map(|(name, wiring)| Placed {
                name,
                hears: Hears::Same,
                wiring,
            })
            .collect();
        let out = (0..parts.len()).map(Wire::Part).chain([Wire::Input]);
        let out = out.collect();
        Self::parts::<M>(&[], parts, out)
    }

    /// The wire of the part or the input that is named.
    #[must_use]
    pub fn wire(&self, name: &str) -> Option<Wire> {
        let Inside::Parts { inputs, parts, .. } = &self.inside else {
            return None;
        };
        let part = parts.iter().position(|part| part.name == name);
        part.map(Wire::Part).or_else(|| {
            let at = inputs.iter().position(|input| input == name)?;
            Some(if inputs.len() == 1 {
                Wire::Input
            } else {
                Wire::InputAt(at)
            })
        })
    }

    /// The least count of ticks after which a change on `from` can be heard in the output. A wire that carries several
    /// values is one wire here, so the delay that is given can be shorter than the machine's, and never longer.
    #[must_use]
    pub fn delay(&self, from: Wire) -> Delay {
        match &self.inside {
            Inside::Part(Answers::All(delay)) => *delay,
            Inside::Part(Answers::Each(delays)) => match from {
                Wire::Input => delays.iter().copied().min().unwrap_or(Delay::Never),
                Wire::InputAt(at) => delays.get(at).copied().unwrap_or(Delay::Never),
                Wire::Part(_) => Delay::Never,
            },
            Inside::Parts { parts, out, .. } => {
                let mut given: Vec<Delay> = Vec::with_capacity(parts.len());
                for (at, part) in parts.iter().enumerate() {
                    let heard = |wires: &[Wire]| least(wires, from, &given);
                    let delay = if from == Wire::Part(at) {
                        Delay::After(0)
                    } else {
                        match &part.hears {
                            Hears::Same => match from {
                                Wire::Input | Wire::InputAt(_) => part.wiring.delay(from),
                                Wire::Part(_) => Delay::Never,
                            },
                            Hears::One(wires) => heard(wires) + part.wiring.delay(Wire::Input),
                            Hears::Each(inputs) => inputs
                                .iter()
                                .enumerate()
                                .map(|(i, wires)| {
                                    heard(wires) + part.wiring.delay(Wire::InputAt(i))
                                })
                                .min()
                                .unwrap_or(Delay::Never),
                        }
                    };
                    given.push(delay);
                }
                least(out, from, &given)
            }
        }
    }

    fn write(&self, f: &mut fmt::Formatter<'_>, depth: usize) -> fmt::Result {
        let Inside::Parts { inputs, parts, out } = &self.inside else {
            return Ok(());
        };
        let pad = 2 * depth;
        for part in parts {
            write!(f, "\n{:pad$}{}", "", part.name)?;
            if matches!(part.wiring.inside, Inside::Part(_)) {
                write!(f, ": {}", part.wiring.name)?;
            }
            let all = |wires: &[Wire]| listed(wires, inputs, parts);
            let heard: Vec<(String, Delay)> = match &part.hears {
                Hears::Same => Vec::new(),
                Hears::One(wires) if wires.is_empty() => Vec::new(),
                Hears::One(wires) => vec![(all(wires), part.wiring.delay(Wire::Input))],
                Hears::Each(places) => places
                    .iter()
                    .enumerate()
                    .map(|(at, wires)| (all(wires), part.wiring.delay(Wire::InputAt(at))))
                    .collect(),
            };
            for (at, (wires, delay)) in heard.into_iter().enumerate() {
                f.write_str(if at == 0 { " <- " } else { ", " })?;
                f.write_str(&wires)?;
                match delay {
                    Delay::After(0) => {}
                    Delay::After(ticks) => write!(f, " (after {ticks})")?,
                    Delay::Never => f.write_str(" (never)")?,
                }
            }
            part.wiring.write(f, depth + 1)?;
        }
        write!(f, "\n{:pad$}-> {}", "", listed(out, inputs, parts))
    }
}

/// The least delay from `from` to any of `wires`, where `given` holds the delay to each part that stands before.
fn least(wires: &[Wire], from: Wire, given: &[Delay]) -> Delay {
    wires
        .iter()
        .map(|&wire| match (wire, from) {
            (Wire::Part(part), _) => given[part],
            (Wire::Input, Wire::Input | Wire::InputAt(_)) | (Wire::InputAt(_), Wire::Input) => {
                Delay::After(0)
            }
            (Wire::InputAt(a), Wire::InputAt(b)) if a == b => Delay::After(0),
            (Wire::Input | Wire::InputAt(_), Wire::InputAt(_) | Wire::Part(_)) => Delay::Never,
        })
        .min()
        .unwrap_or(Delay::Never)
}

/// The names of `wires`: one alone, or a list of them, as a function hears them.
fn listed(wires: &[Wire], inputs: &[String], parts: &[Placed]) -> String {
    let names: Vec<String> = wires
        .iter()
        .map(|&wire| match wire {
            Wire::Input => match inputs {
                [one] => one.clone(),
                _ => "input".to_owned(),
            },
            Wire::InputAt(at) => inputs
                .get(at)
                .map_or_else(|| format!("input[{at}]"), Clone::clone),
            Wire::Part(part) => parts[part].name.clone(),
        })
        .collect();
    match names.as_slice() {
        [one] => one.clone(),
        many => format!("({})", many.join(", ")),
    }
}

/// A type's name without the paths of the modules.
#[must_use]
pub fn short(name: &str) -> String {
    let mut out = String::new();
    let mut segment = 0;
    let mut chars = name.chars().peekable();
    while let Some(c) = chars.next() {
        if c == ':' && chars.next_if_eq(&':').is_some() {
            out.truncate(segment);
        } else {
            out.push(c);
            if !(c.is_alphanumeric() || c == '_') {
                segment = out.len();
            }
        }
    }
    out
}

/// The machine and its clock, then each part on a line, its own parts below it, and what the output is made of.
impl fmt::Display for Wiring {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} on {}", self.name, self.clock)?;
        self.write(f, 1)
    }
}
