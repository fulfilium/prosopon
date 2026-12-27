//! The laws on a board whose server changes by itself, and what each of its listeners is told.

#[path = "worlds/station.rs"]
mod station;

use proptest::prelude::*;
use simulator::prelude::*;
use simulator::{MoveOf, System, laws, schedules};
use station::Staff::{Calls, PutUp};
use station::Who::{Door, Hall, Street};
use station::{Do, Light, Station};

fn any() -> impl Strategy<Value = Vec<MoveOf<Station>>> {
    let whos = &[Hall, Door, Street];
    let words = || prop::sample::select(&["Platform 2", "Late"] as &'static [_]);
    let does = prop_oneof![Just(Do::Space), words().prop_map(Do::Pin)];
    let own = prop_oneof![
        (prop::sample::select(whos), does).prop_map(|(who, act)| Act(who, act)),
        words().prop_map(|words| Happens(PutUp(words))),
        words().prop_map(|words| Happens(Calls(words))),
    ];
    schedules(whos, own, 40)
}

proptest! {
    // A minute has thousands of frames. `PROPTEST_CASES` still asks for more.
    #![proptest_config(ProptestConfig::with_cases(ProptestConfig::default().cases / 4))]

    #[test]
    fn the_station_replays(schedule in any()) {
        laws::replays(&Station::default(), &schedule);
    }

    #[test]
    fn every_board_reads_the_same_in_the_end(schedule in any()) {
        laws::converges(&Station::default(), &schedule);
    }

    #[test]
    fn what_is_in_view_of_a_board_holds_still(schedule in any()) {
        laws::holds_still(opened(), &schedule);
    }

    #[test]
    fn no_board_misses_a_call(schedule in any()) {
        laws::keeps(&Station::default(), &schedule);
    }
}

fn opened() -> System<Station> {
    System::new(Station::default()).run([Open(Hall), Open(Door), Open(Street)])
}

#[test]
fn a_call_that_was_lost_with_its_connection_comes_with_the_next_one() {
    laws::converges(
        &Station::default(),
        &[
            Open(Hall),
            Arrive(Frame(Hall)),
            Happens(Calls("Platform 2")),
            Again(Frame(Hall)),
            Happens(Calls("Late")),
            Lose(Frame(Hall)),
            Cut(Hall),
            Happens(PutUp("Late")),
            Back(Hall),
        ],
    );
}

#[test]
fn the_minute_the_light_and_the_keys() {
    let end = opened().run([Wait(160), Act(Hall, Do::Space), Wait(60_000)]);
    let (hall, door) = (end.model(Hall), end.model(Door));
    assert_eq!(hall.light, Light::Still);
    assert_eq!(door.light, Light::Blinks { times: 3760 });
    assert_eq!(hall.minute, door.minute);
    assert_eq!(hall.minute, opened().model(Hall).minute + 1);
}

#[test]
fn what_one_board_pins_the_other_on_its_device_counts() {
    let end = opened().run([Act(Hall, Do::Pin("Late")), Arrive(Keep(Hall))]);
    let pinned = [Hall, Door, Street].map(|who| end.model(who).pinned);
    assert_eq!(pinned, [1, 1, 0]);
}
