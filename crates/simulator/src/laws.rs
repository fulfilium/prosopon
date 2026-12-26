//! What holds of every schedule of a system. Each law panics where it fails, so a property test shrinks the schedule and
//! prints it as Rust.

use std::collections::BTreeSet;

use crate::moves::Move;
use crate::system::System;
use crate::world::{Reads, World};

/// Replay: one schedule gives one run, to the byte of every input, effect and patch at every place.
pub fn replays<W: World>(world: &W, schedule: &[Move<W::Who, W::Act>]) {
    let run = || System::new(world.clone()).run(schedule.iter().cloned());
    let (one, other) = (run(), run());
    for (who, _) in one.pages() {
        assert_eq!(one.log(who), other.log(who), "{who:?} in two runs");
    }
}

/// Convergence. After each move every open page reads what the facts it has mean. Once everything on its way has
/// arrived, every open page has each fact that any open page had, and reads what one place with all of them reads.
pub fn converges<W: Reads>(world: &W, schedule: &[Move<W::Who, W::Act>]) {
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
    let end = end.settle();
    let all: BTreeSet<_> = had.union(&known(&end)).cloned().collect();
    for (who, model) in end.pages() {
        let facts = end.world().facts(model);
        let lacks: Vec<_> = all.difference(&facts).collect();
        assert!(lacks.is_empty(), "{who:?} never heard {lacks:?}");
        reads_as(&end, who, &all, "with all there is");
    }
}

fn known<W: Reads>(system: &System<W>) -> BTreeSet<W::Fact> {
    system
        .pages()
        .flat_map(|(_, model)| system.world().facts(model))
        .collect()
}

fn reads_as<W: Reads>(system: &System<W>, who: W::Who, facts: &BTreeSet<W::Fact>, when: &str) {
    let world = system.world();
    assert_eq!(
        world.reads(system.model(who)),
        world.meaning(who, facts, &system.held(who)),
        "{who:?} {when}, on the left, against what it means"
    );
}
