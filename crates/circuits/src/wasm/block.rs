//! The function that takes a block of ticks of one clock.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::ops::Range;

use super::bytes::{self, EIGHT, Function, Lane, Local, VECTOR, Width};
use super::order::{self, Loop, Order, Step, Stretches};
use super::versions::{Asks, Constants, Owner, Version, Versions, Whole};
use super::{
    Address, Before, Begins, Blocks, Code, Compiles, Held, Holds, Joining, Row, Stage, Tables,
    counts, locals, row, width,
};
use crate::circuit::Table;
use crate::layer::{Id, Shape};
use crate::spans::Lengths;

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

/// The layers that join runs of a loop.
type Joins = BTreeMap<Id, Lengths>;

/// The layers that join the places of a loop: in runs that end at its stretches, or all of them, which ends after it.
struct Joined {
    runs: Joins,
    whole: Vec<Id>,
}

/// Where a loop leaves each layer.
type Goes = BTreeMap<Id, Vec<Address>>;

/// Where a loop is while the module runs: in which stretch, and at which of its places.
struct Stretch<'a> {
    of: &'a Stretches,
    at: Local,
    place: Local,
    end: Local,
}

/// In which of the steps outside loops each layer is worked out and heard.
struct Times {
    worked: BTreeMap<Id, usize>,
    last_heard: BTreeMap<Id, usize>,
    /// Those that another step hears than the one that works them out.
    across: BTreeSet<Id>,
}

impl Times {
    fn new<S: Compiles>(table: &Table<S>, order: &Order) -> Self {
        fn number(
            steps: &[Step],
            worked: &mut BTreeMap<Id, usize>,
            asked: &mut Vec<(Id, usize)>,
            at: &mut usize,
        ) {
            for step in steps {
                match step {
                    Step::When(_, _, steps) => number(steps, worked, asked, at),
                    Step::Layer(id) | Step::Joins(id, _) => {
                        worked.insert(*id, *at);
                        *at += 1;
                    }
                    Step::Loop(looped) => {
                        let layers = order::layers(&looped.steps).into_iter();
                        worked.extend(layers.map(|id| (id, *at)));
                        for whole in looped.versions.told() {
                            let owners = whole.owners.asked().into_iter();
                            asked.extend(owners.map(|owner| (owner.asks, *at)));
                        }
                        asked.extend(looped.versions.asked().into_iter().map(|id| (*id, *at)));
                        *at += 1;
                    }
                }
            }
        }
        let (mut worked, mut asked) = (BTreeMap::new(), vec![]);
        number(&order.steps, &mut worked, &mut asked, &mut 0);
        let joins = order::joins(&order.steps);
        // Each part with the step that hears it, and the step before which it may not be gone. A loop writes what a tick
        // keeps where that value stands, so no later round may read it there. A round reads a part in its own place
        // before it writes that place, and a layer that joins runs reads its parts so too. What is heard in runs may be
        // read after it is written, and so may the truth that a loop asks for.
        let heard = worked.iter().flat_map(|(id, at)| {
            let join = joins.contains_key(id);
            let joins = &joins;
            table.hears(*id).into_iter().map(move |(part, runs)| {
                let (part, done) = match order.owned.get(&part) {
                    // A part without a row is read from its owners, each up to the end of its run. Only a join that ends
                    // each run no sooner writes them after that. Another layer writes them place by place.
                    Some((owners, read)) => {
                        let count = table.node(*owners).places;
                        let mut writers = table.parts(*owners).into_iter();
                        let behind = writers.all(|writer| {
                            joins.get(&writer).is_some_and(|by| behind(by, read, count))
                        });
                        (*owners, join && behind)
                    }
                    None => (part, runs.is_none() || join),
                };
                (part, *at, if done { *at } else { at + 1 })
            })
        });
        let asked = asked.into_iter().map(|(asks, at)| (asks, at, at + 1));
        let mut last_heard = BTreeMap::new();
        let mut across = BTreeSet::new();
        for (part, at, until) in heard.chain(asked) {
            let last = last_heard.entry(part).or_insert(until);
            *last = until.max(*last);
            if worked.get(&part) != Some(&at) {
                across.insert(part);
            }
        }
        Times {
            worked,
            last_heard,
            across,
        }
    }
}

/// Whether a join that leaves the value of each run of `by` at the end of that run writes behind a loop that reads the
/// value of each run of `read` up to that run's end. There are `count` runs, those of every copy of the maps.
fn behind(by: &Lengths, read: &Lengths, count: usize) -> bool {
    (0..count).all(|run| {
        let places = read.run(run);
        places.is_empty() || places.end <= by.run(run).end
    })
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
    /// The layers that are one value in each place, whose row is that of their part.
    shared: BTreeSet<Id>,
    /// Where each loop that leaves constants in stretches remembers which version each was in last, by the first of its
    /// layers.
    remember: BTreeMap<Id, Address>,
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
        shared: BTreeSet::new(),
        remember: BTreeMap::new(),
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
    let end = tick.forget(&mut function, end);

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
    ) -> (Goes, usize) {
        let mut goes = Goes::new();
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
                    self.shared.insert(id);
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

    /// Finds room from `end` on for the versions that loops remember of their stretches, and says that they know none. A block
    /// begins so, and it does not matter who changed the state before it.
    fn forget(&mut self, function: &mut Function, mut end: usize) -> usize {
        let begin = end.next_multiple_of(VECTOR);
        for looped in self.order.loops() {
            let maps = self.order.maps(self.table, looped);
            let stretches = Stretches::new(looped.places, maps.iter());
            let versions = looped.versions.told();
            let versions = versions.iter().flat_map(|whole| whole.owners.told());
            let mut versions = versions.into_iter();
            let leaves =
                versions.any(|version| !version.left.is_empty() || !version.joined.is_empty());
            if leaves {
                // A loop without runs is one stretch.
                let count = stretches.map_or(1, |stretches| stretches.ends.len());
                let places = count.next_multiple_of(EIGHT);
                let at = row(Lane::Truth, places, end);
                let (base, offset) = (self.state, at.start);
                let first = order::layers(&looped.steps)[0];
                self.remember.insert(first, Address { base, offset });
                end = at.end;
            }
        }
        let nothing = Row {
            lane: Lane::Truth,
            places: EIGHT,
            held: Holds::Constant(false.bytes()),
        };
        let (base, offset) = (self.state, begin);
        let places = end.saturating_sub(begin) / Lane::Truth.size();
        function.over(places, |function, place| {
            let to = Address { base, offset }.at(function, place, Lane::Truth);
            nothing.store(function, to);
        });
        end
    }

    /// The instructions of steps, for all places of a row or for eight of them from `first` on.
    fn steps(
        &self,
        function: &mut Function,
        goes: &Goes,
        steps: &[Step],
        first: Local,
        lanes: &mut Lanes,
    ) {
        for step in steps {
            match step {
                Step::When(truth, holds, steps) => match &self.rows[truth].held {
                    Holds::Constant(bytes) if bool::of(bytes) != *holds => {}
                    Holds::Constant(_) => self.steps(function, goes, steps, first, lanes),
                    Holds::Each(_) | Holds::Locals(_) | Holds::Memory(..) => {
                        self.rows[truth].some(function, *holds);
                        function.when(|function| self.steps(function, goes, steps, first, lanes));
                    }
                },
                Step::Layer(id) if self.order.owned.contains_key(id) => {}
                Step::Layer(id) => {
                    self.layer(function, *id, first);
                    self.store(function, goes, *id, first);
                }
                Step::Joins(id, _) => {
                    self.join(function, *id, first, Stage::Round, lanes);
                    function.write(bytes::DROP);
                }
                Step::Loop(looped) => self.over(function, goes, looped),
            }
        }
    }

    fn over(&self, function: &mut Function, goes: &Goes, looped: &Loop) {
        let joins = order::joins(&looped.steps);
        let mut lanes = Lanes::new();
        for id in joins.keys() {
            self.join(function, *id, self.state, Stage::Begin, &mut lanes);
            function.write(bytes::DROP);
        }
        // The loop is one run for a layer of one place, and the others end in it, by the runs of the stretches.
        let (whole, runs): (Joins, Joins) = joins
            .into_iter()
            .partition(|(id, _)| self.table.node(*id).places == 1);
        let joined = Joined {
            runs,
            whole: whole.into_keys().collect(),
        };
        let maps = self.order.maps(self.table, looped);
        let stretches = Stretches::new(looped.places, maps.iter());
        self.ask_whole(
            function,
            goes,
            looped,
            &looped.versions,
            stretches.as_ref(),
            &joined,
            &mut lanes,
        );
    }

    /// Asks the truths of the whole circuit, and has the loop for each answer.
    #[expect(clippy::too_many_arguments, reason = "they are one loop's")]
    fn ask_whole(
        &self,
        function: &mut Function,
        goes: &Goes,
        looped: &Loop,
        versions: &Versions,
        stretches: Option<&Stretches>,
        joined: &Joined,
        lanes: &mut Lanes,
    ) {
        match versions {
            Asks::Told(whole) => function.aside(|function| {
                self.whole(function, goes, looped, whole, stretches, joined, lanes);
            }),
            Asks::Ask(truth, next) => {
                let row = &self.rows[truth];
                row.value().get(function, row.lane, 0);
                let [not, so] = &**next;
                function.open();
                self.ask_whole(function, goes, looped, so, stretches, joined, lanes);
                function.otherwise();
                self.ask_whole(function, goes, looped, not, stretches, joined, lanes);
                function.close();
            }
        }
    }

    /// The loop when the truths of the whole circuit have their answers.
    #[expect(clippy::too_many_arguments, reason = "they are one loop's")]
    fn whole(
        &self,
        function: &mut Function,
        goes: &Goes,
        looped: &Loop,
        whole: &Whole,
        stretches: Option<&Stretches>,
        joined: &Joined,
        lanes: &mut Lanes,
    ) {
        let places = looped.places;
        if let Some(stretches) = stretches {
            let (place, stretch) = (function.zero(), function.zero());
            function.until(place, places, |function| {
                let end = self.look_up(function, &stretches.ends, stretch, 0);
                let at = Stretch {
                    of: stretches,
                    at: stretch,
                    place,
                    end,
                };
                self.ask_owners(function, goes, looped, &whole.owners, &at, joined, lanes);
                function.further(stretch, 1);
            });
        } else {
            let Asks::Told(version) = &whole.owners else {
                unreachable!("an asked owner makes stretches")
            };
            let tick = self.with(&version.constants);
            if !version.steps.is_empty() {
                function.over(places, |function, place| {
                    tick.round(function, goes, &version.steps, place, lanes);
                });
            }
            let (stretch, state, output) = (function.zero(), function.zero(), function.zero());
            tick.leave_known(
                function,
                goes,
                looped,
                version,
                stretch,
                [state, output],
                places,
                |_, _| {},
            );
        }
        for id in &joined.whole {
            if let Some(bytes) = whole.joined.get(id) {
                function.constant(self.rows[id].lane, Width::One, bytes);
                self.leave_joined(function, goes, *id, self.state);
            } else {
                self.end(function, goes, *id, self.state, lanes);
            }
        }
    }

    /// Asks the truths of owners at a stretch, and works it out for each answer.
    #[expect(clippy::too_many_arguments, reason = "they are one loop's")]
    fn ask_owners(
        &self,
        function: &mut Function,
        goes: &Goes,
        looped: &Loop,
        owners: &Asks<Owner, Version>,
        at: &Stretch,
        joined: &Joined,
        lanes: &mut Lanes,
    ) {
        match owners {
            Asks::Told(version) => function.aside(|function| {
                self.version(function, goes, looped, version, at, joined, lanes);
            }),
            Asks::Ask(owner, next) => {
                let run = self.run(function, &at.of.runs(&owner.runs), at.at, 0);
                let asks = &self.rows[&owner.asks];
                let truth = asks.value().at(function, run, asks.lane);
                truth.get(function, asks.lane, 0);
                let [not, so] = &**next;
                function.open();
                self.ask_owners(function, goes, looped, so, at, joined, lanes);
                function.otherwise();
                self.ask_owners(function, goes, looped, not, at, joined, lanes);
                function.close();
            }
        }
    }

    /// A stretch when all that the loop asks has its answer.
    #[expect(clippy::too_many_arguments, reason = "they are one loop's")]
    fn version(
        &self,
        function: &mut Function,
        goes: &Goes,
        looped: &Loop,
        version: &Version,
        at: &Stretch,
        joined: &Joined,
        lanes: &mut Lanes,
    ) {
        let tick = self.with(&version.constants);
        // Where the stretch begins, for what is left there after its rounds have read what it held.
        let start = |function: &mut Function| {
            let place = function.local(Lane::Truth, Width::One);
            function.get(at.place);
            function.set(place);
            place
        };
        let starts = [start(function), start(function)];
        if version.steps.is_empty() {
            function.get(at.end);
            function.set(at.place);
        } else {
            tick.stretch(function, goes, &version.steps, at, lanes);
        }
        // A sum without a round has its value at the end of its run.
        let sums = |function: &mut Function, goes: &Goes| {
            for (id, runs) in &joined.runs {
                if let Some(bytes) = version.joined.get(id) {
                    tick.at_the_end(function, &at.of.runs(runs), at, |function, run| {
                        function.constant(self.rows[id].lane, Width::One, bytes);
                        tick.leave_joined(function, goes, *id, run);
                    });
                }
            }
        };
        tick.leave_known(function, goes, looped, version, at.at, starts, at.end, sums);
        let ends = order::joins(&version.steps);
        let ends = ends.into_keys().filter_map(|id| {
            let runs = joined.runs.get(&id)?;
            Some((id, runs.clone()))
        });
        tick.ends(function, goes, ends.collect(), at, lanes);
    }

    /// Leaves what a version of a loop knows without a round, in a stretch whose rounds are done. What stands at one place
    /// from tick to tick is left there by the first tick of the ticks of one version that come one after another, and what
    /// stands elsewhere at each tick by each. `starts` has a local with the first place of the stretch for each of the two.
    #[expect(clippy::too_many_arguments, reason = "they are one stretch's")]
    fn leave_known(
        &self,
        function: &mut Function,
        goes: &Goes,
        looped: &Loop,
        version: &Version,
        stretch: Local,
        starts: [Local; 2],
        end: impl Into<bytes::Count> + Copy,
        sums: impl Fn(&mut Function, &Goes),
    ) {
        let to = |stays: bool| {
            let goes = goes.iter().map(|(id, to)| {
                let to = to.iter().filter(|to| (to.base == self.state) == stays);
                (*id, to.copied().collect())
            });
            goes.collect::<Goes>()
        };
        let [state, output] = starts;
        if let Some(remember) = self.remember.get(&order::layers(&looped.steps)[0]) {
            let Address { base, offset } = remember.at(function, stretch, Lane::Truth);
            function.load(Lane::Truth, Width::One, base, offset);
            function.i32(version.number);
            function.write(bytes::I32_DIFFERS);
            function.when(|function| {
                function.store(Lane::Truth, Width::One, base, offset, |function| {
                    function.i32(version.number);
                });
                let stays = to(true);
                self.leave_constants(function, &stays, &version.left, state, end);
                sums(function, &stays);
            });
        }
        let elsewhere = to(false);
        self.leave_constants(function, &elsewhere, &version.left, output, end);
        sums(function, &elsewhere);
    }

    /// Puts the constants of these layers where the loop leaves them, from `place` to `end`.
    fn leave_constants(
        &self,
        function: &mut Function,
        goes: &Goes,
        layers: &[Id],
        place: Local,
        end: impl Into<bytes::Count>,
    ) {
        let rows = layers.iter().copied();
        let rows = rows.filter(|id| goes.get(id).is_some_and(|to| !to.is_empty()));
        let rows: Vec<Id> = rows.collect();
        if !rows.is_empty() {
            function.until(place, end, |function| {
                for id in &rows {
                    self.store(function, goes, *id, place);
                }
                function.further(place, EIGHT);
            });
        }
    }

    /// `body` for the run of a map that a stretch is in, when the stretch is the last of the run.
    fn at_the_end(
        &self,
        function: &mut Function,
        runs: &Vec<usize>,
        at: &Stretch,
        body: impl FnOnce(&mut Function, Local),
    ) {
        let run = self.run(function, runs, at.at, 0);
        if counts(runs) {
            body(function, run);
        } else {
            let next = self.run(function, runs, at.at, 1);
            function.get(run);
            function.get(next);
            function.write(bytes::I32_DIFFERS);
            function.when(|function| body(function, run));
        }
    }

    /// The same tick where these layers are constant.
    fn with(&self, constants: &Constants) -> Self {
        let mut rows = self.rows.clone();
        for (id, bytes) in constants {
            if let Some(row) = rows.get_mut(id) {
                row.held = Holds::Constant(bytes.clone());
            }
        }
        Tick {
            rows,
            shared: self.shared.clone(),
            remember: self.remember.clone(),
            ..*self
        }
    }

    /// What a layer hears in this tick: a choice on a constant truth hears one side.
    fn hears(&self, id: Id) -> Vec<(Id, Option<Lengths>)> {
        if let Shape::Choose {
            when,
            then,
            otherwise,
        } = self.table.node(id).shape()
            && let Some(Holds::Constant(when)) = self.rows.get(&when).map(|row| &row.held)
        {
            let side = if bool::of(when) { then } else { otherwise };
            return vec![(side, None)];
        }
        self.table.hears(id)
    }

    /// The instructions of one round of a loop.
    fn round(
        &self,
        function: &mut Function,
        goes: &Goes,
        steps: &[Step],
        place: Local,
        lanes: &mut Lanes,
    ) {
        let layers = order::layers(steps);
        let joins = order::joins(steps);
        let heard = layers.iter().flat_map(|id| {
            let hears = self.hears(*id).into_iter();
            let hears = hears.filter(|(_, runs)| runs.is_none() || joins.contains_key(id));
            hears.map(|(part, _)| part)
        });
        let heard = heard.chain(order::tested(steps));
        let before: BTreeSet<_> = heard.filter(|part| !layers.contains(part)).collect();
        for part in &before {
            self.rows[part].load_at(function, place);
        }
        self.steps(function, goes, steps, place, lanes);
    }

    /// The rounds of a loop in one stretch.
    fn stretch(
        &self,
        function: &mut Function,
        goes: &Goes,
        steps: &[Step],
        at: &Stretch,
        lanes: &mut Lanes,
    ) {
        for id in self.order.owned_in(self.table, steps) {
            let (owners, runs) = &self.order.owned[&id];
            // It is no local when the loop asked this very truth.
            if let Holds::Each(local) = self.rows[&id].held {
                let run = self.run(function, &at.of.runs(runs), at.at, 0);
                let owners = &self.rows[owners];
                let value = owners.value().at(function, run, owners.lane);
                value.get(function, owners.lane, 0);
                function.fill(owners.lane);
                function.set(local);
            }
        }
        function.until(at.place, at.end, |function| {
            self.round(function, goes, steps, at.place, lanes);
            function.further(at.place, EIGHT);
        });
    }

    /// Ends the layers that join runs of the loop, where the stretch is the last of the run.
    fn ends(
        &self,
        function: &mut Function,
        goes: &Goes,
        joins: Joins,
        at: &Stretch,
        lanes: &mut Lanes,
    ) {
        let mut by_runs = BTreeMap::<Vec<usize>, Vec<Id>>::new();
        for (id, runs) in joins {
            by_runs.entry(at.of.runs(&runs)).or_default().push(id);
        }
        for (runs, joins) in by_runs {
            self.at_the_end(function, &runs, at, |function, run| {
                for id in &joins {
                    self.end(function, goes, *id, run, lanes);
                }
            });
        }
    }

    /// Leaves eight places of a layer from `first` on.
    fn store(&self, function: &mut Function, goes: &Goes, id: Id, first: Local) {
        for to in goes.get(&id).into_iter().flatten() {
            let to = to.at(function, first, self.rows[&id].lane);
            self.rows[&id].store(function, to);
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
    fn end(&self, function: &mut Function, goes: &Goes, id: Id, run: Local, lanes: &mut Lanes) {
        self.join(function, id, run, Stage::End, lanes);
        self.leave_joined(function, goes, id, run);
    }

    /// Gives such a layer the value before it, for a run.
    fn leave_joined(&self, function: &mut Function, goes: &Goes, id: Id, run: Local) {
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
        if let (Holds::Locals(locals), Width::One) = (&self.rows[&id].held, width(row.places)) {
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
            (_, Shape::Each(..)) if self.shared.contains(&id) => &[],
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
