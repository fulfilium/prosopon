//! The laws on the page on which Ada and Bo write to each other, and stories.

mod worlds;

use proptest::prelude::*;
use simulator::prelude::*;
use simulator::{Line, Move, Reads, System, laws, schedules};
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
    fn all_read_the_same_once_everything_arrived(mut schedule in any(&[Ada, AdaToo, Bo])) {
        schedule.retain(|happens| !matches!(happens, Device(..)));
        laws::converges(&Relay, &schedule);
    }

    #[test]
    fn all_read_the_same_also_on_a_device_that_refuses(schedule in any(&[Ada, Bo])) {
        laws::converges(&Relay, &schedule);
    }

    #[test]
    fn nothing_is_lost(schedule in any(&[Ada, AdaToo, Bo])) {
        laws::keeps(&Relay, &schedule);
    }

    #[test]
    fn what_is_in_view_holds_still(schedule in reading()) {
        let open = System::new(Relay).run([Open(Ada), Open(AdaToo), Open(Bo)]).settle();
        // A letter of Bo's is on its way to Ada, older than the last row that she reads.
        let read = open.run([Act(Ada, Write("Lunch?"))]).settle();
        // Bo's device keeps the message and then signs it.
        let kept = read.run([Act(Bo, Write("Hi")), Arrive(Keep(Bo)), Arrive(Keep(Bo))]);
        let sent = kept.run([Arrive(Request(Bo, 0))]);
        laws::holds_still(sent.run([Wait(1_000), Act(Ada, Write("At one"))]), &schedule);
    }
}

/// As [`any`], with more of what brings a person a row they did not write while they read, and the word on their own.
fn reading() -> impl Strategy<Value = Vec<Move<Who, Write>>> {
    let whos = &[Ada, AdaToo, Bo];
    let word = prop::sample::select(&["Tea?", "At five", "Yes"] as &'static [_]);
    let reader = || prop::sample::select(whos);
    let own = prop_oneof![
        2 => (prop::sample::select(whos), word).prop_map(|(who, word)| Act(who, Write(word))),
        8 => prop_oneof![
            Just(Keep(Ada)),
            Just(Keep(Bo)),
            Just(Request(Ada, 0)),
            Just(Request(Bo, 0)),
            Just(Answer(Ada, 0)),
            Just(Answer(Bo, 0)),
            Just(Frame(Ada)),
            Just(Frame(AdaToo)),
            Just(Frame(Bo)),
        ]
        .prop_map(Arrive),
        4 => (reader(), 0..3usize, 1..4usize)
            .prop_map(|(who, from, rows)| Look(who, from..from + rows)),
    ];
    schedules(whos, own, 24)
}

/// Both pages are open and have heard each other.
fn met() -> System<Relay> {
    System::new(Relay).run([Open(Ada), Open(Bo)]).settle()
}

#[test]
fn a_letter_that_arrives_twice_is_read_once_also_after_a_reload() {
    let end = met().run([
        Act(Ada, Write("Tea?")),
        // Ada's device keeps the message, then signs it.
        Arrive(Keep(Ada)),
        Arrive(Keep(Ada)),
        Again(Request(Ada, 0)),
        Arrive(Request(Ada, 0)),
        Arrive(Frame(Bo)),
        Arrive(Frame(Bo)),
        // Bo's device keeps the message and what Bo has read, then signs what Bo has read.
        Arrive(Keep(Bo)),
        Arrive(Keep(Bo)),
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

/// Ada's first letter is lost. Her next one brings her older message to Bo, above the one that Bo reads, and says that
/// Bo's arrived.
#[test]
fn a_late_message_waits_also_in_the_letter_that_says_yours_arrived() {
    laws::holds_still(
        met().run([Act(Ada, Write("Tea?")), Wait(1_000), Act(Bo, Write("Hi"))]),
        &[
            Arrive(Keep(Ada)),
            Arrive(Keep(Ada)),
            Arrive(Keep(Bo)),
            Arrive(Keep(Bo)),
            Arrive(Request(Bo, 0)),
            Look(Bo, 0..1),
            Arrive(Frame(Ada)),
            Arrive(Keep(Ada)),
            Arrive(Keep(Ada)),
            Lose(Request(Ada, 0)),
            Wait(60_000),
            Arrive(Keep(Ada)),
            Arrive(Keep(Ada)),
            Arrive(Request(Ada, 0)),
            Arrive(Frame(Bo)),
        ],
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

/// The refusal is in the foot of the page, which [`Reads`] does not read.
#[test]
fn a_page_says_that_its_device_kept_nothing() {
    let warns = |system: &System<Relay>| {
        let words = b"Not kept: this device has no room left.";
        let drew = |line: &Line| match line {
            Line::Drew { patches } => patches.windows(words.len()).any(|part| part == words),
            Line::Opened { .. }
            | Line::Acted
            | Line::Input { .. }
            | Line::Reply { .. }
            | Line::Wrote { .. }
            | Line::Listens { .. }
            | Line::Asked { .. }
            | Line::Shown { .. }
            | Line::Closed => false,
        };
        system.log(Bo).iter().any(drew)
    };
    let writes = Act(Bo, Write("Hi"));
    assert!(!warns(&met().run([writes.clone()]).settle()));
    assert!(warns(&met().run([
        Device(Bo, Unkept(NoRoom)),
        writes,
        // The device has no room for the message, signs it all the same, and has no room for it then.
        Arrive(Keep(Bo)),
        Arrive(Keep(Bo)),
        Arrive(Keep(Bo))
    ])));
}

/// Ada's message reaches the relay before Bo's page is open, so nobody hears it. Bo's first letter says that he has
/// nothing, and it comes to Ada before the word that her own letter was taken.
#[test]
fn a_letter_that_crossed_the_opening_of_its_reader_is_sent_again() {
    laws::converges(
        &Relay,
        &[
            Open(Ada),
            Arrive(Request(Ada, 0)),
            Arrive(Answer(Ada, 0)),
            Act(Ada, Write("Hi")),
            Arrive(Request(Ada, 0)),
            Open(Bo),
            Arrive(Request(Bo, 0)),
            Arrive(Frame(Ada)),
        ],
    );
}

/// The letter that Bo's page sent before the reload arrives after the one it sent since. It says that Bo has the
/// message, which the device refused and the reload lost.
#[test]
fn a_late_letter_does_not_hide_what_a_reload_lost() {
    laws::converges(
        &Relay,
        &[
            Open(Ada),
            Device(Bo, Unkept(NoRoom)),
            Open(Bo),
            Arrive(Request(Bo, 0)),
            Arrive(Answer(Bo, 0)),
            Act(Bo, Write("Hi")),
            Open(Bo),
            Arrive(Request(Bo, 1)),
        ],
    );
}
