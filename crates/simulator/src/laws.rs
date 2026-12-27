//! What a test asks of any schedule of a system. Each law panics where it fails, so a property test shrinks the schedule and
//! prints it as Rust.

use std::collections::BTreeSet;

use crate::moves::{Move, Parcel};
use crate::system::System;
use crate::world::{MoveOf, Reads, World};

/// Replay: one schedule gives one run, to the byte of every input, effect and patch at every place.
pub fn replays<W: World>(world: &W, schedule: &[MoveOf<W>]) {
    let run = || System::new(world.clone()).run(schedule.iter().cloned());
    let (one, other) = (run(), run());
    for who in one.places() {
        assert_eq!(one.log(who), other.log(who), "{who:?} in two runs");
    }
}

/// Convergence. After each move every open page reads what the facts it has mean. Once everything on its way has
/// arrived, every open page has each fact that any page had that was open at the end, and reads what one place with all
/// of them reads. A fact that a page lost before the end is not missed here: that is [`keeps`].
pub fn converges<W: Reads>(world: &W, schedule: &[MoveOf<W>]) {
    let end = schedule
        .iter()
        .cloned()
        .fold(System::new(world.clone()), |system, happens| {
            let system = system.run([happens]);
            for (who, model) in system.pages() {
                reads_as(
                    &system,
                    who,
                    &system.world().facts(model),
                    "with what it has",
                );
            }
            system
        });
    let had = known(&end);
    all_read(&end.settle(), &had);
}

/// Nothing is lost. On devices that keep what they are given, each fact that a page had at a moment when its device had
/// written all that it asked for is there once every page was opened again and everything has arrived, and every page
/// has it. The law leaves the schedule's [`Move::Device`] out. It does not hold of an act that is meant to forget.
pub fn keeps<W: Reads>(world: &W, schedule: &[MoveOf<W>]) {
    let kept = schedule
        .iter()
        .filter(|happens| !matches!(happens, Move::Device(..)));
    let (end, mut had) = kept.cloned().fold(
        (System::new(world.clone()), BTreeSet::new()),
        |(system, mut had), happens| {
            let system = system.run([happens]);
            had.extend(written(&system));
            (system, had)
        },
    );
    let end = end.settle();
    had.extend(written(&end));
    let whos = end.places();
    all_read(&end.run(whos.into_iter().map(Move::Open)).settle(), &had);
}

/// Every open page has the facts of `had` and of every other, and reads what they mean.
fn all_read<W: Reads>(end: &System<W>, had: &BTreeSet<W::Fact>) {
    let all: BTreeSet<_> = had.union(&known(end)).cloned().collect();
    for (who, model) in end.pages() {
        let facts = end.world().facts(model);
        let lacks: Vec<_> = all.difference(&facts).collect();
        assert!(lacks.is_empty(), "{who:?} never heard {lacks:?}");
        reads_as(end, who, &all, "with all there is");
    }
}

fn known<W: Reads>(system: &System<W>) -> BTreeSet<W::Fact> {
    system
        .pages()
        .flat_map(|(_, model)| system.world().facts(model))
        .collect()
}

/// What the pages have whose devices have nothing left to write.
fn written<W: Reads>(system: &System<W>) -> BTreeSet<W::Fact> {
    let writes = |who| {
        system
            .on_their_way()
            .any(|parcel| parcel == Parcel::Keep(who))
    };
    system
        .pages()
        .filter(|(who, _)| !writes(*who))
        .flat_map(|(_, model)| system.world().facts(model))
        .collect()
}

fn reads_as<W: Reads>(system: &System<W>, who: W::Who, facts: &BTreeSet<W::Fact>, when: &str) {
    let world = system.world();
    assert_eq!(
        world.reads(system.model(who)),
        world.meaning(who, facts, &system.things(who)),
        "{who:?} {when}, on the left, against what it means"
    );
}
