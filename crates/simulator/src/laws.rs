//! What a test asks of any schedule of a system. Each law panics where it fails, so a property test shrinks the schedule and
//! prints it as Rust.

use std::collections::{BTreeMap, BTreeSet};

use viewtree::asks::Handle;
use viewtree::{News, Path};

use crate::moves::{Move, Parcel};
use crate::page::Line;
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

/// What a person who reads relies on, of every page from `start` on. Between two moves of theirs, the rows that were in
/// view stand as they stood, the ones between them too, and at the start of a page no row comes in front of them. Rows
/// that the model has and the page does not draw are told of as new, and a page that reads other than its model says so.
/// After [`Move::Apply`] the page draws the rows of its model, and no more of them are new than it said. A move that
/// brings the answer to an ask of theirs is their move too, and so is a write of theirs reaching their device.
pub fn holds_still<W: Reads>(start: System<W>, schedule: &[MoveOf<W>]) {
    let mut looked = BTreeMap::<W::Who, Looked>::new();
    schedule
        .iter()
        .cloned()
        .enumerate()
        .fold(start, |system, (step, happens)| {
            let before = screens(&system);
            let writes_own = match happens {
                Move::Arrive(Parcel::Keep(of)) | Move::Again(Parcel::Keep(of)) => {
                    system.writes_own(of).then(|| system.world().device(of))
                }
                _ => None,
            };
            let system = system.run([happens.clone()]);
            let after = screens(&system);
            looked.retain(|who, _| {
                let opened =
                    |screens: &BTreeMap<W::Who, Screen>| screens.get(who).map(|s| s.opened);
                opened(&before) == opened(&after)
            });
            for (who, now) in &after {
                let was = before.get(who);
                let own = |was: &Screen| {
                    theirs(&happens, who)
                        || writes_own == Some(system.world().device(*who))
                        || !was.awaited.is_subset(&now.awaited)
                };
                if let (Some(looked), Some(was)) = (looked.get(who), was)
                    && !own(was)
                {
                    assert!(
                        looked.stands(&was.rows, &now.rows),
                        "move {step} moved what {who:?} had in view: {:?} then {:?}",
                        was.rows,
                        now.rows,
                    );
                }
                told(&system, step, *who, now);
                if matches!(happens, Move::Apply(of) if of == *who)
                    && let Some(was) = was
                {
                    applied(&system, *who, was, now);
                }
            }
            // The range of a look counts the rows that the page drew before it.
            if let Move::Look(who, rows) = happens
                && let Some(was) = before.get(&who)
            {
                let end = rows.end.min(was.rows.len());
                let start = rows.start.min(end);
                let rows = was.rows[start..end].to_vec();
                looked.insert(who, Looked { start, rows });
            }
            system
        });
}

/// What stands on a page, what it tells of as new, and what its model would have it draw.
struct Screen {
    rows: Vec<Path>,
    model_rows: Vec<Path>,
    news: News,
    awaited: BTreeSet<Handle>,
    /// How many pages were opened at the place, this one included.
    opened: usize,
}

/// What the person last had in view: the rows, and how many the page drew before them.
struct Looked {
    start: usize,
    rows: Vec<Path>,
}

impl Looked {
    /// Whether what was in view `before` is in view `after`.
    fn stands(&self, before: &[Path], after: &[Path]) -> bool {
        // A move of their own may have put the rows they had in view in another order.
        let at = |row| before.iter().position(|other| other == row);
        let present = || self.rows.iter().filter_map(at);
        let (Some(first), Some(last)) = (present().min(), present().max()) else {
            return true;
        };
        // A page at its start has no anchor, so a row in front of the first would move it.
        if self.start == 0 {
            after.starts_with(&before[..=last])
        } else {
            let run = &before[first..=last];
            after.windows(run.len()).any(|other| other == run)
        }
    }
}

fn screens<W: World>(system: &System<W>) -> BTreeMap<W::Who, Screen> {
    system
        .pages()
        .map(|(who, _)| {
            let page = system.page(who);
            let screen = Screen {
                rows: system.rows(who),
                model_rows: page.model_rows(),
                news: page.news(),
                awaited: page.awaited().clone(),
                opened: system
                    .log(who)
                    .iter()
                    .filter(|line| matches!(line, Line::Opened { .. }))
                    .count(),
            };
            (who, screen)
        })
        .collect()
}

/// Whether a move is one that the person of `who` makes on this page.
fn theirs<Who: PartialEq, Act, Event>(happens: &Move<Who, Act, Event>, who: &Who) -> bool {
    match happens {
        Move::Act(of, _)
        | Move::Look(of, _)
        | Move::Apply(of)
        | Move::Open(of)
        | Move::Close(of)
        | Move::Hide(of)
        | Move::Show(of) => of == who,
        Move::Arrive(_)
        | Move::Again(_)
        | Move::Happens(_)
        | Move::Lose(_)
        | Move::Cut(_)
        | Move::Back(_)
        | Move::Wait(_)
        | Move::Device(..) => false,
    }
}

/// What the page does not draw of its model is told of.
fn told<W: Reads>(system: &System<W>, step: usize, who: W::Who, now: &Screen) {
    let world = system.world();
    let drawn: BTreeSet<&Path> = now.rows.iter().collect();
    let held = now
        .model_rows
        .iter()
        .filter(|row| !drawn.contains(row))
        .count();
    let new = match now.news {
        News::New { rows } => rows as usize,
        News::None | News::Changed { .. } => 0,
    };
    assert!(
        held <= new,
        "move {step}: {held} rows wait and {who:?} is told of {:?}",
        now.news
    );
    if world.reads(system.seen(who)) != world.reads(system.model(who)) {
        assert_ne!(now.news, News::None, "move {step}: {who:?} is not told");
    }
}

fn applied<W: Reads>(system: &System<W>, who: W::Who, before: &Screen, after: &Screen) {
    let world = system.world();
    assert_eq!(
        world.reads(system.seen(who)),
        world.reads(system.model(who)),
        "{who:?} pressed and something still waits"
    );
    assert_eq!(
        after.rows, after.model_rows,
        "{who:?} pressed and the page draws other rows than its model has"
    );
    let new = after
        .rows
        .iter()
        .filter(|row| !before.rows.contains(row))
        .count();
    let told = match before.news {
        News::New { rows } => rows as usize,
        News::None | News::Changed { .. } => 0,
    };
    assert!(
        new <= told,
        "{who:?} was told of {:?} and got {new} new rows",
        before.news
    );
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
