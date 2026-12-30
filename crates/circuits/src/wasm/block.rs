//! The function that takes a block of ticks of one clock.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use super::bytes::{self, Function, Lane, Local, Width};
use super::order::{self, Step};
use super::{
    Address, Before, Begins, Blocks, Code, Compiles, Holds, Row, Tables, locals, row, width,
};
use crate::circuit::Table;
use crate::layer::{Id, Shape};

/// A value that a tick leaves in memory: an output, or what a delay or a crossing keeps.
struct Leaves {
    of: Id,
    to: Address,
    /// The delay or the crossing whose value of the tick before stands there.
    over: Option<Id>,
}

/// A delay or a crossing that locals keep from tick to tick.
struct Cut {
    id: Id,
    /// Where it stands between two blocks.
    at: Address,
    locals: Vec<Local>,
    /// What it takes at each tick of this clock. A crossing from another clock takes nothing.
    takes: Option<Id>,
}

/// In which of the steps outside loops each layer is worked out and heard.
struct Times {
    worked: BTreeMap<Id, usize>,
    last_heard: BTreeMap<Id, usize>,
    /// Those that another step hears than the one that works them out.
    across: BTreeSet<Id>,
}

impl Times {
    fn new<S: Compiles>(table: &Table<S>, steps: &[Step]) -> Self {
        fn number(steps: &[Step], worked: &mut BTreeMap<Id, usize>, at: &mut usize) {
            for step in steps {
                match step {
                    Step::When(_, _, steps) => number(steps, worked, at),
                    Step::Layer(id) => {
                        worked.insert(*id, *at);
                        *at += 1;
                    }
                    Step::Loop(_, steps) => {
                        worked.extend(order::layers(steps).into_iter().map(|id| (id, *at)));
                        *at += 1;
                    }
                }
            }
        }
        let mut worked = BTreeMap::new();
        number(steps, &mut worked, &mut 0);
        let mut last_heard = BTreeMap::new();
        let mut across = BTreeSet::new();
        for (id, at) in &worked {
            for (part, runs) in table.hears(*id) {
                // What a later round hears in runs may not be gone after this one.
                let until = if runs.is_some() { at + 1 } else { *at };
                let last = last_heard.entry(part).or_insert(until);
                *last = until.max(*last);
                if worked.get(&part) != Some(at) {
                    across.insert(part);
                }
            }
        }
        Times {
            worked,
            last_heard,
            across,
        }
    }
}

/// What the instructions of a tick are written from.
struct Tick<'a, S: Compiles> {
    table: &'a Table<S>,
    /// The numbers of places whose rows loops work out.
    sizes: &'a BTreeSet<usize>,
    tables: &'a Tables,
    blocks: &'a Blocks,
    /// Where the state begins, and the records of this tick.
    state: Local,
    input: Local,
    output: Local,
    rows: BTreeMap<Id, Row>,
}

/// The function, and where the rows end that it keeps in memory from `after` on.
pub(super) fn block<S: Compiles>(
    table: &Table<S>,
    sizes: &BTreeSet<usize>,
    tables: &Tables,
    kept: &[(Id, Range<usize>)],
    after: usize,
    blocks: &Blocks,
) -> (Function, usize) {
    let (mut function, [input, output, ticks]) = Function::new();
    let mut tick = Tick {
        table,
        sizes,
        tables,
        blocks,
        // It is never set, and a local begins with 0, which is where the state is.
        state: function.local(Lane::Truth, Width::One),
        input,
        output,
        rows: BTreeMap::new(),
    };
    let (cuts, mut leaves) = tick.keep(&mut function, kept);
    let outputs = blocks.outputs.rows.iter().map(|(of, offset)| {
        let (base, offset) = (output, *offset);
        Leaves {
            of: *of,
            to: Address { base, offset },
            over: None,
        }
    });
    let (long, outputs): (Vec<_>, Vec<_>) = outputs.partition(|output| tick.in_memory(output.of));
    leaves.extend(long);

    let given = cuts.iter().filter_map(|cut| cut.takes);
    let left = leaves.iter().chain(&outputs).map(|leaves| leaves.of);
    let steps = order::steps(table, sizes, left.chain(given));
    let times = Times::new(table, &steps);
    let (now, last) = tick.leave(&times, leaves);
    let (goes, end) = tick.hold(&mut function, &times, now, &last, after);

    function.repeat(ticks, |function| {
        tick.steps(function, &goes, &steps, tick.state);
        for Leaves { of, to, .. } in &outputs {
            tick.rows[of].store(function, *to);
        }
        tick.take(function, &cuts);
        // The cuts have what they hear of these in locals before one goes to memory.
        tick.leave_last(function, &last);
        for (address, record) in [(tick.input, &blocks.inputs), (tick.output, &blocks.outputs)] {
            function.get(address);
            function.size(record.size);
            function.write(bytes::I32_ADD);
            function.set(address);
        }
    });
    for cut in cuts.iter().filter(|cut| cut.takes.is_some()) {
        tick.rows[&cut.id].store(&mut function, cut.at);
    }
    (function, end)
}

impl<S: Compiles> Tick<'_, S> {
    fn in_memory(&self, id: Id) -> bool {
        self.sizes.contains(&self.table.node(id).places)
    }

    /// Gives a row to each delay and each crossing that this clock hears or gives a value.
    fn keep(
        &mut self,
        function: &mut Function,
        kept: &[(Id, Range<usize>)],
    ) -> (Vec<Cut>, Vec<Leaves>) {
        let on = |id: Id| self.table.node(id).clock == self.blocks.clock;
        let (mut cuts, mut leaves) = (vec![], vec![]);
        for (id, at) in kept {
            let id = *id;
            let takes = self.table.parts(id).into_iter().find(|part| on(*part));
            if !on(id) && takes.is_none() {
                continue;
            }
            let node = self.table.node(id);
            let places = node.places;
            let (lane, _) = S::answer(&node.layer, Begins);
            let locals = locals(function, lane, places);
            let at = Address {
                base: self.state,
                offset: at.start,
            };
            let held = if self.in_memory(id) {
                leaves.extend(takes.map(|of| Leaves {
                    of,
                    to: at,
                    over: Some(id),
                }));
                Holds::Memory(at, locals)
            } else {
                cuts.push(Cut {
                    id,
                    at,
                    locals: locals.clone(),
                    takes,
                });
                Holds::Locals(locals)
            };
            let row = Row { lane, places, held };
            if let Holds::Locals(locals) = &row.held {
                row.load(function, locals, at);
            }
            self.rows.insert(id, row);
        }
        (cuts, leaves)
    }

    /// Those that the loop which works them out leaves where they have to stand, and those that have to wait for the end of
    /// the tick, because a later step hears what stood there before.
    fn leave(&self, times: &Times, leaves: Vec<Leaves>) -> (Vec<Leaves>, Vec<Leaves>) {
        let left: BTreeSet<Id> = leaves.iter().map(|leaves| leaves.of).collect();
        leaves.into_iter().partition(|leaves| {
            let step = times.worked.get(&leaves.of);
            let step = step.filter(|_| !order::spread(self.table, leaves.of));
            step.is_some_and(|step| {
                leaves.over.is_none_or(|cut| {
                    let heard = times.last_heard.get(&cut);
                    !left.contains(&cut) && heard.is_none_or(|last| last <= step)
                })
            })
        })
    }

    /// Gives a row to each layer that is worked out, and says where a loop leaves it. Rows that another step hears stand in
    /// memory from `end` on.
    fn hold(
        &mut self,
        function: &mut Function,
        times: &Times,
        now: Vec<Leaves>,
        last: &[Leaves],
        mut end: usize,
    ) -> (BTreeMap<Id, Vec<Address>>, usize) {
        let mut goes = BTreeMap::<Id, Vec<Address>>::new();
        for Leaves { of, to, .. } in now {
            goes.entry(of).or_default().push(to);
        }
        for (at, node) in self.table.nodes.iter().enumerate() {
            let id = Id(at);
            let places = node.places;
            let (lane, before) = S::answer(&node.layer, Begins);
            let held = match (node.shape(), before) {
                (_, Before::First(_)) => continue,
                (_, Before::Constant(value)) => Holds::Constant(value),
                (Shape::Input, Before::Nothing) if self.in_memory(id) => {
                    let mut inputs = self.blocks.inputs.rows.iter();
                    let Some((_, offset)) = inputs.find(|(input, _)| *input == id) else {
                        continue;
                    };
                    let (base, offset) = (self.input, *offset);
                    Holds::Memory(Address { base, offset }, locals(function, lane, places))
                }
                (_, Before::Nothing) if !times.worked.contains_key(&id) => continue,
                (Shape::Each(one, _), Before::Nothing) if self.rows[&one].is_each(places) => {
                    self.rows[&one].held.clone()
                }
                (Shape::Each(..), Before::Nothing) if order::spread(self.table, id) => {
                    Holds::Each(function.local(lane, Width::Lanes))
                }
                (
                    Shape::Is
                    | Shape::Input
                    | Shape::Choose { .. }
                    | Shape::Earlier(_)
                    | Shape::Each(..)
                    | Shape::Operation
                    | Shape::Output { .. },
                    Before::Nothing,
                ) => {
                    let heard = times.across.contains(&id) || last.iter().any(|last| last.of == id);
                    let locals = locals(function, lane, places);
                    if self.in_memory(id) && heard {
                        // Where it is left in any case, it is heard from there.
                        let goes = goes.entry(id).or_insert_with(|| {
                            let at = row(lane, places, end);
                            let (base, offset) = (self.state, at.start);
                            end = at.end;
                            vec![Address { base, offset }]
                        });
                        Holds::Memory(goes[0], locals)
                    } else {
                        Holds::Locals(locals)
                    }
                }
            };
            self.rows.insert(id, Row { lane, places, held });
        }
        (goes, end)
    }

    /// The instructions of steps, for all places of a row or for eight of them from `first` on.
    fn steps(
        &self,
        function: &mut Function,
        goes: &BTreeMap<Id, Vec<Address>>,
        steps: &[Step],
        first: Local,
    ) {
        for step in steps {
            match step {
                Step::When(truth, holds, steps) => {
                    self.rows[truth].some(function, *holds);
                    function.when(|function| self.steps(function, goes, steps, first));
                }
                Step::Layer(id) => {
                    self.layer(function, *id, first);
                    for to in goes.get(id).into_iter().flatten() {
                        let to = to.at(function, first, self.rows[id].lane);
                        self.rows[id].store(function, to);
                    }
                }
                Step::Loop(places, steps) => function.over(*places, |function, place| {
                    let layers = order::layers(steps);
                    let parts = layers.iter().flat_map(|id| self.table.hears(*id));
                    let parts = parts.filter(|(_, runs)| runs.is_none());
                    let own = parts.map(|(part, _)| part).chain(order::tested(steps));
                    let before = own.filter(|part| !layers.contains(part));
                    for part in before.collect::<BTreeSet<_>>() {
                        self.rows[&part].load_at(function, place);
                    }
                    self.steps(function, goes, steps, place);
                }),
            }
        }
    }

    /// The instructions that give a layer its value in this tick, or eight places of it from `first` on.
    fn layer(&self, function: &mut Function, id: Id, first: Local) {
        let row = &self.rows[&id];
        let node = self.table.node(id);
        let locals: &[Local] = match (&row.held, node.shape()) {
            // What it holds is a constant, or the value of its one part.
            (Holds::Constant(_), _) => &[],
            (_, Shape::Each(one, _)) if self.rows[&one].is_each(row.places) => &[],
            (Holds::Each(local), _) => std::slice::from_ref(local),
            (Holds::Locals(locals) | Holds::Memory(_, locals), _) => locals,
        };
        let mut inputs = self.blocks.inputs.rows.iter();
        if let Some((_, offset)) = inputs.find(|(input, _)| *input == id) {
            let (base, offset) = (self.input, *offset);
            row.load(function, locals, Address { base, offset });
            return;
        }
        for (vector, local) in locals.iter().enumerate() {
            let mut code = Code {
                function,
                rows: &self.rows,
                tables: self.tables,
                width: width(row.places),
                places: row.places,
                first,
                vector,
            };
            S::answer(&node.layer, &mut code);
            function.set(*local);
        }
    }

    /// Gives each cut its next value. All of them are on the stack before one is set, so a delay of a delay takes the value
    /// of the tick before.
    fn take(&self, function: &mut Function, cuts: &[Cut]) {
        let mut taken: Vec<Local> = vec![];
        for cut in cuts {
            if let Some(part) = cut.takes {
                taken.extend(&cut.locals);
                for vector in 0..cut.locals.len() {
                    self.rows[&part].get(function, vector);
                }
            }
        }
        for local in taken.into_iter().rev() {
            function.set(local);
        }
    }

    fn leave_last(&self, function: &mut Function, last: &[Leaves]) {
        for size in self.sizes {
            let last = last.iter();
            let last = last.filter(|leaves| self.table.node(leaves.of).places == *size);
            let last: Vec<_> = last.collect();
            if last.is_empty() {
                continue;
            }
            function.over(*size, |function, place| {
                for of in last.iter().map(|leaves| leaves.of).collect::<BTreeSet<_>>() {
                    self.rows[&of].load_at(function, place);
                }
                for Leaves { of, to, .. } in last {
                    let to = to.at(function, place, self.rows[of].lane);
                    self.rows[of].store(function, to);
                }
            });
        }
    }
}
