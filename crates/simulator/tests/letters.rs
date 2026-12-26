//! The laws on the page on which Ada and Bo write to each other, and two stories.

mod worlds;

use proptest::prelude::*;
use prosopon::Keeping;
use simulator::Move::{Act, Again, Arrive, Close, Device, Lose, Open};
use simulator::Parcel::{Frame, Request};
use simulator::{Move, Reads, System, laws, schedules};
use worlds::letters::Who::{self, Ada, AdaToo, Bo};
use worlds::letters::{Relay, Write};

fn any(whos: &'static [Who]) -> impl Strategy<Value = Vec<Move<Who, Write>>> {
    let words = prop::sample::select(&["Hi", "Tea?", "At five"] as &'static [_]);
    let writes = (prop::sample::select(whos), words);
    schedules(
        whos,
        writes.prop_map(|(who, words)| Act(who, Write(words))),
        40,
    )
}

proptest! {
    // Each run signs and checks some dozens of letters. `PROPTEST_CASES` still asks for more.
    #![proptest_config(ProptestConfig::with_cases(ProptestConfig::default().cases / 4))]

    #[test]
    fn one_schedule_is_one_run(schedule in any(&[Ada, Bo])) {
        laws::replays(&Relay, &schedule);
    }

    #[test]
    fn all_read_the_same_once_everything_arrived(schedule in any(&[Ada, Bo])) {
        laws::converges(&Relay, &schedule);
    }

    #[test]
    fn two_tabs_read_the_same_on_a_device_that_keeps(mut schedule in any(&[Ada, AdaToo, Bo])) {
        schedule.retain(|happens| !matches!(happens, Device(..)));
        laws::converges(&Relay, &schedule);
    }

    #[test]
    fn nothing_is_lost(schedule in any(&[Ada, AdaToo, Bo])) {
        laws::keeps(&Relay, &schedule);
    }
}

/// Both pages are open and have heard each other.
fn met() -> System<Relay> {
    System::new(Relay).run([Open(Ada), Open(Bo)]).settle()
}

#[test]
fn a_letter_that_arrives_twice_is_read_once_also_after_a_reload() {
    let end = met().run([
        Act(Ada, Write("Tea?")),
        Again(Request(Ada, 0)),
        Arrive(Request(Ada, 0)),
        Arrive(Frame(Bo)),
        Arrive(Frame(Bo)),
        Open(Bo),
    ]);
    let read = end.world().reads(end.model(Bo));
    assert_eq!(
        read.iter()
            .map(|said| said.words.as_str())
            .collect::<Vec<_>>(),
        ["Tea?"]
    );
}

/// Ada's second tab got the message from her device, and Bo is owed it although the tab that wrote it is gone.
#[test]
fn a_second_tab_sends_what_a_closed_one_could_not() {
    let end = System::new(Relay)
        .run([Open(Ada), Open(AdaToo), Open(Bo)])
        .settle()
        .run([Act(Ada, Write("Hi")), Lose(Request(Ada, 0)), Close(Ada)])
        .settle();
    let read = end.world().reads(end.model(Bo));
    assert_eq!(
        read.iter()
            .map(|said| said.words.as_str())
            .collect::<Vec<_>>(),
        ["Hi"]
    );
}

/// The letter Bo wrote before the reload arrives after the one he wrote since. It says that he has the message, which
/// his device refused and the reload lost.
#[test]
fn a_late_letter_does_not_hide_what_a_reload_lost() {
    laws::converges(
        &Relay,
        &[
            Open(Ada),
            Device(Bo, Keeping::NoRoom),
            Open(Bo),
            Act(Bo, Write("Hi")),
            Open(Bo),
            Arrive(Request(Bo, 2)),
        ],
    );
}
