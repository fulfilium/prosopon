//! The function that takes a block of ticks of one clock.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::ops::Range;

use super::bytes::{self, EIGHT, Function, Lane, Local, Width};
use super::order::{self, Order, Step, Stretches};
use super::{
    Address, Before, Begins, Blocks, Code, Compiles, Holds, Joining, Row, Stage, Tables, counts,
    locals, row, width,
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

/// The lanes of each layer that joins the places of a loop.
type Lanes = BTreeMap<Id, VecDeque<Vec<Local>>>;

/// In which of the steps outside loops each layer is worked out and heard.
struct Times {
    worked: BTreeMap<Id, usize>,
    last_heard: BTreeMap<Id, usize>,
    /// Those that another step hears than the one that works them out.
    across: BTreeSet<Id>,
}

impl Times {
    fn new<S: Compiles>(table: &Table<S>, order: &Order) -> Self {
        fn number(steps: &[Step], worked: &mut BTreeMap<Id, usize>, at: &mut usize) {
            for step in steps {
                match step {
                    Step::When(_, _, steps) => number(steps, worked, at),
                    Step::Layer(id) | Step::Joins(id, _) => {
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
        number(&order.steps, &mut worked, &mut 0);
        let joins = order::joins(&order.steps);
        let mut last_heard = BTreeMap::new();
        let mut across = BTreeSet::new();
        for (id, at) in &worked {
            for (part, runs) in order.hears(table, *id) {
                // What a later round hears in runs may not be gone after this one.
                let ends = runs.is_none() || joins.contains_key(id);
                let until = if ends { *at } else { at + 1 };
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
    order: &'a Order,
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
    order: &Order,
) -> (Function, usize) {
    let (mut function, [input, output, ticks]) = Function::new();
    let mut tick = Tick {
        table,
        sizes,
        order,
        tables,
        blocks,
        // It is never set, and a local begins with 0, which is where the state is.
        state: function.local(Lane::Truth, Width::One),
        input,
        output,
        rows: BTreeMap::new(),
    };
    let (cuts, mut leaves) = tick.keep(&mut function, kept);
    let outputs = blocks.outputs.rows.iter().map(|(of, offset, _)| {
        let (base, offset) = (output, *offset);
        Leaves {
            of: *of,
            to: Address { base, offset },
            over: None,
        }
    });
    let (long, outputs): (Vec<_>, Vec<_>) = outputs.partition(|output| tick.in_memory(output.of));
    leaves.extend(long);

    let times = Times::new(table, order);
    let (now, last) = tick.leave(&times, leaves);
    let (goes, end) = tick.hold(&mut function, &times, now, &last, after);

    function.repeat(ticks, |function| {
        tick.steps(
            function,
            &goes,
            &order.steps,
            tick.state,
            &mut BTreeMap::new(),
        );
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
                    let Some((_, offset, _)) = inputs.find(|(input, ..)| *input == id) else {
                        continue;
                    };
                    let (base, offset) = (self.input, *offset);
                    Holds::Memory(Address { base, offset }, locals(function, lane, places))
                }
                (_, Before::Nothing) if !times.worked.contains_key(&id) => continue,
                _ if self.order.owned.contains_key(&id) => {
                    Holds::Each(function.local(lane, Width::Lanes))
                }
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
        lanes: &mut Lanes,
    ) {
        for step in steps {
            match step {
                Step::When(truth, holds, steps) => {
                    self.rows[truth].some(function, *holds);
                    function.when(|function| self.steps(function, goes, steps, first, lanes));
                }
                Step::Layer(id) if self.order.owned.contains_key(id) => {}
                Step::Layer(id) => {
                    self.layer(function, *id, first);
                    for to in goes.get(id).into_iter().flatten() {
                        let to = to.at(function, first, self.rows[id].lane);
                        self.rows[id].store(function, to);
                    }
                }
                Step::Joins(id, _) => {
                    self.join(function, *id, first, Stage::Round, lanes);
                    function.write(bytes::DROP);
                }
                Step::Loop(places, steps) => self.over(function, goes, *places, steps),
            }
        }
    }

    /// The instructions of a loop over so many places.
    fn over(
        &self,
        function: &mut Function,
        goes: &BTreeMap<Id, Vec<Address>>,
        places: usize,
        steps: &[Step],
    ) {
        let layers = order::layers(steps);
        let joins = order::joins(steps);
        let heard = layers.iter().flat_map(|id| {
            let hears = self.table.hears(*id).into_iter();
            let hears = hears.filter(|(_, runs)| runs.is_none() || joins.contains_key(id));
            hears.map(|(part, _)| part)
        });
        let heard = heard.chain(order::tested(steps));
        let before: BTreeSet<_> = heard.filter(|part| !layers.contains(part)).collect();

        let mut lanes = Lanes::new();
        // The loop is one run for a layer of one place, and the others end in it, by the runs of the stretches.
        let mut whole = vec![];
        let mut ends = vec![];
        for (id, runs) in &joins {
            self.join(function, *id, self.state, Stage::Begin, &mut lanes);
            function.write(bytes::DROP);
            match self.table.node(*id).places {
                1 => whole.push(*id),
                _ => ends.push((*id, runs)),
            }
        }
        let round = |function: &mut Function, place, lanes: &mut Lanes| {
            for part in &before {
                self.rows[part].load_at(function, place);
            }
            self.steps(function, goes, steps, place, lanes);
        };
        let maps = self.order.maps(self.table, steps);
        if let Some(stretches) = Stretches::new(places, maps.iter()) {
            let (place, stretch) = (function.zero(), function.zero());
            function.until(place, places, |function| {
                let end = self.look_up(function, &stretches.ends, stretch, 0);
                for id in self.order.owned_in(self.table, steps) {
                    let (owners, runs) = &self.order.owned[&id];
                    let run = self.run(function, &stretches.runs(runs), stretch, 0);
                    self.own(function, id, *owners, run);
                }
                function.until(place, end, |function| {
                    round(function, place, &mut lanes);
                    function.further(place, EIGHT);
                });
                let mut by_runs = BTreeMap::<Vec<usize>, Vec<Id>>::new();
                for (id, runs) in ends {
                    by_runs.entry(stretches.runs(runs)).or_default().push(id);
                }
                for (runs, joins) in by_runs {
                    let run = self.run(function, &runs, stretch, 0);
                    let mut end = |function: &mut Function| {
                        for id in &joins {
                            self.end(function, goes, *id, run, &mut lanes);
                        }
                    };
                    if counts(&runs) {
                        end(function);
                    } else {
                        let next = self.run(function, &runs, stretch, 1);
                        function.get(run);
                        function.get(next);
                        function.write(bytes::I32_DIFFERS);
                        function.when(end);
                    }
                }
                function.further(stretch, 1);
            });
        } else {
            function.over(places, |function, place| {
                round(function, place, &mut lanes);
            });
        }
        for id in whole {
            self.end(function, goes, id, self.state, &mut lanes);
        }
    }

    /// What a table says at `at` and so many further.
    fn look_up(
        &self,
        function: &mut Function,
        table: &Vec<usize>,
        at: Local,
        further: usize,
    ) -> Local {
        let lane = Lane::Truth;
        let from = function.address(self.state, at, lane);
        let entry = function.local(lane, Width::One);
        let offset = self.tables[table] + further * lane.size();
        function.load(lane, Width::One, from, offset);
        function.set(entry);
        entry
    }

    /// The run that a stretch is in, or the one so many after it. `runs` has that of each stretch.
    fn run(
        &self,
        function: &mut Function,
        runs: &Vec<usize>,
        stretch: Local,
        further: usize,
    ) -> Local {
        if counts(runs) && further == 0 {
            stretch
        } else {
            self.look_up(function, runs, stretch, further)
        }
    }

    /// Gives an owned layer the value of the owner of this run.
    fn own(&self, function: &mut Function, id: Id, owners: Id, run: Local) {
        let (owned, owners) = (&self.rows[&id], &self.rows[&owners]);
        let Holds::Each(local) = owned.held else {
            unreachable!("an owned layer has one value for a run")
        };
        let value = owners.value().at(function, run, owners.lane);
        value.get(function, owners.lane, 0);
        function.fill(owned.lane);
        function.set(local);
    }

    /// The instructions of a layer that joins the places of a loop, for one stage of the loop.
    fn join(&self, function: &mut Function, id: Id, first: Local, stage: Stage, lanes: &mut Lanes) {
        let mut code = Code {
            function,
            rows: &self.rows,
            tables: self.tables,
            width: Width::One,
            places: self.table.node(id).places,
            first,
            vector: 0,
            joining: Joining::Loop(stage, lanes.entry(id).or_default()),
        };
        S::answer(&self.table.node(id).layer, &mut code);
    }

    /// Gives such a layer its value for a run whose places have all been in the loop.
    fn end(
        &self,
        function: &mut Function,
        goes: &BTreeMap<Id, Vec<Address>>,
        id: Id,
        run: Local,
        lanes: &mut Lanes,
    ) {
        self.join(function, id, run, Stage::End, lanes);
        let row = &self.rows[&id];
        let value = function.local(row.lane, Width::One);
        function.set(value);
        for to in goes.get(&id).into_iter().flatten() {
            let to = to.at(function, run, row.lane);
            function.store(row.lane, Width::One, to.base, to.offset, |function| {
                function.get(value);
            });
        }
        // A row of several places is heard from memory alone, because all that hear it are in other loops.
        if let (Holds::Locals(locals), Width::One) = (&row.held, width(row.places)) {
            function.get(value);
            function.set(locals[0]);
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
        if let Some((_, offset, _)) = inputs.find(|(input, ..)| *input == id) {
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
                joining: Joining::Itself,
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
