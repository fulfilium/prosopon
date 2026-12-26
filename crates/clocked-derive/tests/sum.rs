//! An enum of parts is their sum: the variant it is in steps alone on its own events, as that variant's part would on
//! its own, and an event for another variant steps nothing and answers `Gone`. Its reading is pure and its reset
//! fresh, and a change of variant is the owner's.

mod support;

use clocked::laws::{self, Route};
use clocked::{Events, Gone, Part, Readout, Runner};
use clocked_derive::Part;
use proptest::prelude::*;
use support::{
    Count, Counter, Key, Sheet, SheetEv, SheetOut, Store, count, sheet, sheet_ev, store,
};

#[global_allocator]
static COUNTING: laws::Counting = laws::Counting;

/// A page in one of two modes: editing a sheet, lent the whole store, or counting, lent the big step.
#[derive(Part)]
#[part(clock = Events, lent = Store, derive(Clone, Debug, PartialEq))]
pub enum Mode {
    #[part(lent = |s: &Store| s)]
    Editing(Sheet),
    #[part(lent = |s: &Store| &s.big_step)]
    Counting(Counter),
}

/// A sum over a part of any type lent a step, under a bound the enum declares.
#[derive(Part)]
#[part(clock = Events, lent = Store, derive(Clone, Debug, PartialEq))]
pub enum Either<M>
where
    M: for<'t> Part<Clock = Events, Lent<'t> = &'t u32>,
{
    #[part(lent = |s: &Store| &s.step)]
    First(M),
    #[part(lent = |s: &Store| &s.big_step)]
    SecondOne(Counter),
}

fn mode_evs() -> impl Strategy<Value = Vec<ModeEv>> {
    prop::collection::vec(
        prop_oneof![
            sheet_ev().prop_map(ModeEv::Editing),
            count().prop_map(ModeEv::Counting),
        ],
        0..24,
    )
}

proptest! {
    #[test]
    fn the_variant_steps_as_its_part_alone(events in mode_evs()) {
        let store = store();
        laws::locality(
            Mode::Editing(sheet()),
            sheet(),
            &store,
            Mode::lent_editing(&store),
            &Route {
                event: |event| match event {
                    ModeEv::Editing(event) => Some(event),
                    ModeEv::Counting(_) => None,
                },
                output: |out: Result<ModeOut, Gone>| match out {
                    Ok(ModeVariant::Editing(out)) => Some(out),
                    Ok(ModeVariant::Counting(_)) | Err(Gone) => None,
                },
                reading: |reading| match reading {
                    ModeVariant::Editing(reading) => Some(reading),
                    ModeVariant::Counting(_) => None,
                },
            },
            &events,
        );
        laws::locality(
            Mode::Counting(Counter(0)),
            Counter(0),
            &store,
            Mode::lent_counting(&store),
            &Route {
                event: |event| match event {
                    ModeEv::Counting(event) => Some(event),
                    ModeEv::Editing(_) => None,
                },
                output: |out: Result<ModeOut, Gone>| match out {
                    Ok(ModeVariant::Counting(out)) => Some(out),
                    Ok(ModeVariant::Editing(_)) | Err(Gone) => None,
                },
                reading: |reading| match reading {
                    ModeVariant::Counting(reading) => Some(reading),
                    ModeVariant::Editing(_) => None,
                },
            },
            &events,
        );
    }

    #[test]
    fn another_variants_event_answers_gone(events in mode_evs()) {
        let store = store();
        let mut mode = Mode::Counting(Counter(0));
        let mut runner = Runner::new(Events);
        for event in events {
            let editing = matches!(event, ModeEv::Editing(_));
            let before = mode.reading();
            let out = runner.step(&mut mode, (&store, event));
            if editing {
                prop_assert_eq!(out, Err(Gone));
                prop_assert_eq!(mode.reading(), before);
            }
        }
    }

    #[test]
    fn a_generic_sum_steps_its_variant(counts in prop::collection::vec(count(), 0..24)) {
        let store = store();
        let events: Vec<_> = counts.into_iter().flat_map(|c| [EitherVariant::First(c), EitherVariant::SecondOne(c)]).collect();
        laws::locality(
            Either::<Counter>::First(Counter(0)),
            Counter(0),
            &store,
            &store.step,
            &Route {
                event: |event| match event {
                    EitherVariant::First(event) => Some(event),
                    EitherVariant::SecondOne(_) => None,
                },
                output: |out| match out {
                    Ok(EitherVariant::First(out)) => Some(out),
                    Ok(EitherVariant::SecondOne(_)) | Err(Gone) => None,
                },
                reading: |reading| match reading {
                    EitherVariant::First(reading) => Some(reading),
                    EitherVariant::SecondOne(_) => None,
                },
            },
            &events,
        );
    }
}

#[test]
fn a_sum_reads_purely_and_resets_fresh() {
    let store = store();
    let input: Vec<(&Store, ModeEv)> = "abcd"
        .chars()
        .flat_map(|letter| {
            [
                ModeEv::Editing(SheetEv::Draft(Key::Type(letter))),
                ModeEv::Editing(SheetEv::Count(Count::Up)),
                ModeEv::Counting(Count::Up),
            ]
        })
        .map(|event| (&store, event))
        .collect();
    for make in [|| Mode::Editing(sheet()), || Mode::Counting(Counter(0))] {
        laws::reading_is_pure(make, 3, &input);
        laws::reset_is_fresh(make, Readout::reading, &input, &input);
    }
}

/// The owner folds the sum's decisions, and changes its variant itself by building the new one, at rest.
#[test]
fn a_change_of_variant_is_the_owners() {
    let store = store();
    let mut mode = Mode::Editing(sheet());
    let mut runner = Runner::new(Events);
    let out = runner.step(
        &mut mode,
        (&store, ModeEv::Editing(SheetEv::Count(Count::Up))),
    );
    assert_eq!(out, Ok(ModeVariant::Editing(SheetOut::Count(2))));
    mode = Mode::Counting(Counter(0));
    assert_eq!(mode.reading(), ModeReading::Counting(0));
    let out = runner.step(&mut mode, (&store, ModeEv::Counting(Count::Up)));
    assert_eq!(out, Ok(ModeVariant::Counting(7)));
}

/// No variants: the empty sum, which no value inhabits, still expands.
#[derive(Part)]
#[part(clock = Events, lent = Store)]
pub enum Never {}
