//! A struct of parts is the routed product of its fields: each field steps alone on its own events, events for two
//! fields commute, and the product agrees with `product!` over its fields lifted to optional inputs, nests
//! associatively, and has the struct of one field as its unit. Its reading is pure and its reset fresh.

mod support;

use clocked::laws::{self, Route, Shape};
use clocked::{Machine, Part, Readout, Reset, Tick};
use clocked_derive::Part;
use proptest::prelude::*;
use support::{Count, Counter, Draft, DraftLent, Event, Key, Said, count, key};

#[global_allocator]
static COUNTING: laws::Counting = laws::Counting;

pub struct Store {
    pub step: u32,
    pub big_step: u32,
    pub limit: usize,
    pub label: String,
    pub inner: Inner,
}

pub struct Inner {
    pub step: u32,
    pub limit: usize,
    pub label: String,
}

fn store() -> Store {
    Store {
        step: 2,
        big_step: 7,
        limit: 3,
        label: "What".to_owned(),
        inner: Inner {
            step: 3,
            limit: 2,
            label: "Note".to_owned(),
        },
    }
}

/// A sheet: a counter and a draft, each lent its own part of the store.
#[derive(Part)]
#[part(clock = Event, lent = Store, derive(Clone, Debug, PartialEq))]
pub struct Sheet {
    #[part(lent = |s: &Store| &s.step)]
    count: Counter,
    #[part(lent = |s: &Store| DraftLent { limit: s.limit, label: &s.label })]
    draft: Draft,
}

fn sheet() -> Sheet {
    Sheet {
        count: Counter(0),
        draft: Draft(String::new()),
    }
}

fn sheet_ev() -> impl Strategy<Value = SheetEv> {
    prop_oneof![
        count().prop_map(SheetEv::Count),
        key().prop_map(SheetEv::Draft)
    ]
}

fn sheet_evs() -> impl Strategy<Value = Vec<SheetEv>> {
    prop::collection::vec(sheet_ev(), 0..24)
}

/// Three fields at one level.
#[derive(Part)]
#[part(clock = Event, lent = Store, derive(Clone, Debug, PartialEq))]
pub struct Flat {
    #[part(lent = |s: &Store| &s.step)]
    a: Counter,
    #[part(lent = |s: &Store| &s.inner.step)]
    c: Counter,
    #[part(lent = |s: &Store| DraftLent { limit: s.inner.limit, label: &s.inner.label })]
    d: Draft,
}

/// The same three fields, the last two nested in a product of their own, lent its own store.
#[derive(Part)]
#[part(clock = Event, lent = Store, derive(Clone, Debug, PartialEq))]
pub struct Nested {
    #[part(lent = |s: &Store| &s.step)]
    a: Counter,
    #[part(lent = |s: &Store| &s.inner)]
    inner_part: InnerPart,
}

#[derive(Part)]
#[part(clock = Event, lent = Inner, derive(Clone, Debug, PartialEq))]
pub struct InnerPart {
    #[part(lent = |i: &Inner| &i.step)]
    c: Counter,
    #[part(lent = |i| DraftLent { limit: i.limit, label: &i.label })]
    d: Draft,
}

/// One field.
#[derive(Part)]
#[part(clock = Event, lent = Store)]
pub struct One {
    #[part(lent = |s: &Store| &s.step)]
    a: Counter,
}

/// No fields: the empty product, which no event reaches.
#[derive(Part)]
#[part(clock = Event, lent = Store, derive(Debug, PartialEq))]
pub struct Nothing {}

/// Two parts of any type lent a step, under a bound the struct declares.
#[derive(Part)]
#[part(clock = Event, lent = Store, derive(Clone, Debug, PartialEq))]
pub struct Twice<M>
where
    M: for<'t> Part<Clock = Event, Lent<'t> = &'t u32>,
{
    #[part(lent = |s: &Store| &s.step)]
    first: M,
    #[part(lent = |s: &Store| &s.big_step)]
    second: M,
}

/// A machine lifted to optional inputs: `None` steps nothing and answers nothing.
struct Lift<M>(M);

impl<M: Machine> Machine for Lift<M> {
    type Clock = M::Clock;
    type In<'t> = Option<M::In<'t>>;
    type Out = Option<M::Out>;
    fn step(&mut self, tick: Tick<M::Clock>, input: Self::In<'_>) -> Self::Out {
        input.map(|input| self.0.step(tick, input))
    }
}

impl<M: Readout> Readout for Lift<M> {
    type Reading = M::Reading;
    fn reading(&self) -> M::Reading {
        self.0.reading()
    }
}

impl<M: Reset> Reset for Lift<M> {
    fn reset(&mut self) {
        self.0.reset();
    }
}

clocked::product! {
    struct Tabulated, TabulatedIn, TabulatedOut, TabulatedReading on Event {
        count: Lift<Counter>,
        draft: Lift<Draft>,
    }
}

proptest! {
    #[test]
    fn each_field_steps_alone(events in sheet_evs()) {
        let store = store();
        laws::locality(
            sheet(),
            Counter(0),
            &store,
            Sheet::lent_count(&store),
            &Route {
                event: |event| match event {
                    SheetEv::Count(event) => Some(event),
                    SheetEv::Draft(_) => None,
                },
                output: |out| match out {
                    SheetOut::Count(out) => Some(out),
                    SheetOut::Draft(_) => None,
                },
                reading: |reading: SheetReading| Some(reading.count),
            },
            &events,
        );
        laws::locality(
            sheet(),
            Draft(String::new()),
            &store,
            Sheet::lent_draft(&store),
            &Route {
                event: |event| match event {
                    SheetEv::Draft(event) => Some(event),
                    SheetEv::Count(_) => None,
                },
                output: |out| match out {
                    SheetOut::Draft(out) => Some(out),
                    SheetOut::Count(_) => None,
                },
                reading: |reading: SheetReading| Some(reading.draft),
            },
            &events,
        );
    }

    #[test]
    fn events_for_two_fields_commute(before in sheet_evs(), count in count(), key in key()) {
        laws::events_commute(sheet, &store(), &before, &SheetEv::Count(count), &SheetEv::Draft(key));
    }

    #[test]
    fn the_product_is_product_over_its_fields_lifted(events in sheet_evs()) {
        let store = store();
        laws::agree(
            Shape {
                machine: sheet(),
                input: |event| (&store, event),
                output: |out| match out {
                    SheetOut::Count(out) => (Some(out), None),
                    SheetOut::Draft(out) => (None, Some(out)),
                },
                observe: |sheet: &Sheet| {
                    let SheetReading { count, draft } = sheet.reading();
                    (count, draft)
                },
            },
            Shape {
                machine: Tabulated { count: Lift(Counter(0)), draft: Lift(Draft(String::new())) },
                input: |event| match event {
                    SheetEv::Count(event) => TabulatedIn {
                        count: Some((Sheet::lent_count(&store), event)),
                        draft: None,
                    },
                    SheetEv::Draft(event) => TabulatedIn {
                        count: None,
                        draft: Some((Sheet::lent_draft(&store), event)),
                    },
                },
                output: |out: TabulatedOut| (out.count, out.draft),
                observe: |product: &Tabulated| {
                    let TabulatedReading { count, draft } = product.reading();
                    (count, draft)
                },
            },
            &events,
        );
    }

    #[test]
    fn products_nest_associatively(events in prop::collection::vec(prop_oneof![
        count().prop_map(FlatEv::A),
        count().prop_map(FlatEv::C),
        key().prop_map(FlatEv::D),
    ], 0..24)) {
        let store = store();
        laws::agree(
            Shape {
                machine: Flat { a: Counter(0), c: Counter(0), d: Draft(String::new()) },
                input: |event| (&store, event),
                output: |out| out,
                observe: |flat: &Flat| {
                    let FlatReading { a, c, d } = flat.reading();
                    (a, c, d)
                },
            },
            Shape {
                machine: Nested {
                    a: Counter(0),
                    inner_part: InnerPart { c: Counter(0), d: Draft(String::new()) },
                },
                input: |event| (&store, match event {
                    FlatEv::A(event) => NestedEv::A(event),
                    FlatEv::C(event) => NestedEv::InnerPart(InnerPartEv::C(event)),
                    FlatEv::D(event) => NestedEv::InnerPart(InnerPartEv::D(event)),
                }),
                output: |out| match out {
                    NestedOut::A(out) => FlatOut::A(out),
                    NestedOut::InnerPart(InnerPartOut::C(out)) => FlatOut::C(out),
                    NestedOut::InnerPart(InnerPartOut::D(out)) => FlatOut::D(out),
                },
                observe: |nested: &Nested| {
                    let NestedReading { a, inner_part: InnerPartReading { c, d } } = nested.reading();
                    (a, c, d)
                },
            },
            &events,
        );
    }

    #[test]
    fn a_struct_of_one_field_is_that_field(counts in prop::collection::vec(count(), 0..24)) {
        let store = store();
        laws::agree(
            Shape {
                machine: One { a: Counter(0) },
                input: |count| (&store, OneEv::A(count)),
                output: |out| match out {
                    OneOut::A(out) => out,
                },
                observe: |one: &One| one.reading().a,
            },
            Shape {
                machine: Counter(0),
                input: |count| (&store.step, count),
                output: |out| out,
                observe: Readout::reading,
            },
            &counts,
        );
    }

    #[test]
    fn a_generic_product_routes_by_field(events in prop::collection::vec(prop_oneof![
        count().prop_map(TwiceField::First),
        count().prop_map(TwiceField::Second),
    ], 0..24)) {
        let store = store();
        laws::locality(
            Twice { first: Counter(0), second: Counter(0) },
            Counter(0),
            &store,
            &store.big_step,
            &Route {
                event: |event| match event {
                    TwiceField::Second(event) => Some(event),
                    TwiceField::First(_) => None,
                },
                output: |out| match out {
                    TwiceField::Second(out) => Some(out),
                    TwiceField::First(_) => None,
                },
                reading: |reading: TwiceReading<Counter>| Some(reading.second),
            },
            &events,
        );
    }
}

#[test]
fn a_product_reads_purely_and_resets_fresh() {
    let store = store();
    let input: Vec<(&Store, SheetEv)> = "abcdefg"
        .chars()
        .flat_map(|letter| [SheetEv::Draft(Key::Type(letter)), SheetEv::Count(Count::Up)])
        .chain([SheetEv::Draft(Key::Erase), SheetEv::Count(Count::Down)])
        .map(|event| (&store, event))
        .collect();
    laws::reading_is_pure(sheet, 3, &input);
    laws::reset_is_fresh(sheet, Readout::reading, &input, &input);
}

/// The getters lend each field its own part of the store, and a decision names the field that made it.
#[test]
fn a_page_folds_each_fields_decision() {
    let store = store();
    let mut sheet = sheet();
    let mut runner = clocked::Runner::new(Event);
    let decide = |out| match out {
        SheetOut::Count(n) => format!("count {n}"),
        SheetOut::Draft(Said::Now(words)) => words,
        SheetOut::Draft(Said::Refused(letter)) => format!("refused {letter}"),
    };
    let mut step = |event| decide(runner.step(&mut sheet, (&store, event)));
    assert_eq!(step(SheetEv::Count(Count::Up)), "count 2");
    assert_eq!(step(SheetEv::Draft(Key::Type('a'))), "What: a");
}

#[test]
fn a_struct_of_no_fields_reads_as_nothing() {
    let mut nothing = Nothing {};
    nothing.reset();
    assert_eq!(nothing.reading(), NothingFields {});
}
