//! A page that keeps facts of its own beside its talk, and that closes at any moment.

#[path = "worlds/room.rs"]
mod room;

use std::collections::BTreeMap;

use proptest::prelude::*;
use prosopon_talk::pair::Side::{self, Ada, Bo};
use room::Do::{Sits, Writes};
use room::Post;
use simulator::prelude::*;
use simulator::{MoveOf, System, laws, schedules};
use viewtree::live::{Fault, Live, Reach, Slot, Source, Syncing};
use viewtree::state::Holder;

fn any() -> impl Strategy<Value = Vec<MoveOf<Post>>> {
    let whos = &[Ada, Bo];
    let words = prop::sample::select(&["Hi", "Tea?", "At five"] as &'static [_]);
    let does = prop_oneof![
        Just(Sits),
        (words, 1..100u64).prop_map(|(words, at)| Writes(words, at))
    ];
    let own = (prop::sample::select(whos), does).prop_map(|(who, act)| Act(who, act));
    schedules(whos, own, 40)
}

/// Both sit at the end: a page at the door hears nobody.
fn both_sit() -> impl Strategy<Value = Vec<MoveOf<Post>>> {
    let sit = [Open(Ada), Open(Bo), Act(Ada, Sits), Act(Bo, Sits)];
    any().prop_map(move |mut schedule| {
        schedule.extend(sit.clone());
        schedule
    })
}

/// Whether the device of `who` has all that its page has.
fn wrote(system: &System<Post>, who: Side) -> bool {
    let here = match &system.model(who).stage {
        room::Stage::Door => true,
        room::Stage::Room(talk) => matches!(talk.device(), Ok(Reach::Here)),
    };
    here && !system.on_their_way().any(|parcel| parcel == Keep(who))
}

/// Both sit, and have heard each other. Few schedules of [`any`] come this far by themselves.
fn met() -> System<Post> {
    let sat = [Open(Ada), Open(Bo), Act(Ada, Sits), Act(Bo, Sits)];
    System::new(Post::default()).run(sat).settle()
}

/// The law of a crash. A page opens as it was after one of its updates, and not before the last move at which its device
/// had everything. At the end both close, so that a schedule is a crash at any moment.
fn opens_as_it_was(mut system: System<Post>, schedule: &[MoveOf<Post>]) {
    // What each may open as, and how many of the updates of its page are among them.
    let mut may = BTreeMap::from([Ada, Bo].map(|who| (who, (vec![None], 0))));
    for (who, page) in system.pages() {
        may.insert(who, (page.was.clone(), page.was.len()));
    }
    for happens in schedule.iter().cloned().chain([Open(Ada), Open(Bo)]) {
        let opened = match happens {
            Open(who) => Some(who),
            _ => None,
        };
        system = system.run([happens]);
        for (who, page) in system.pages() {
            let (was, seen) = may.get_mut(&who).expect("each is one of the two");
            if opened == Some(who) {
                let now = &page.was[0];
                assert!(
                    was.contains(now),
                    "{who:?} opened as {now:?}, and was {was:?}"
                );
                *seen = 0;
            }
            was.extend_from_slice(&page.was[*seen..]);
            *seen = page.was.len();
            if wrote(&system, who) {
                was.drain(..was.len() - 1);
            }
        }
    }
}

proptest! {
    // Each run signs and checks some dozens of letters. `PROPTEST_CASES` still asks for more.
    #![proptest_config(ProptestConfig::with_cases(ProptestConfig::default().cases / 8))]

    #[test]
    fn what_is_in_view_of_the_room_holds_still(schedule in any()) {
        laws::holds_still(met(), &schedule);
    }

    #[test]
    fn one_schedule_is_one_run(schedule in any()) {
        laws::replays(&Post::default(), &schedule);
    }

    /// A page that may not see its device opens at the door whatever is there, so here the device has no room at worst.
    #[test]
    fn a_page_opens_as_it_was_after_one_of_its_writes(mut schedule in any()) {
        schedule.retain(|happens| !matches!(happens, Device(_, Unkept(Barred))));
        opens_as_it_was(System::new(Post::default()), &schedule);
        opens_as_it_was(met(), &schedule);
    }

    #[test]
    fn who_sits_reads_all_once_everything_arrived(schedule in both_sit()) {
        laws::converges(&Post::default(), &schedule);
    }

    #[test]
    fn nothing_that_a_device_kept_is_lost(schedule in both_sit()) {
        laws::keeps(&Post::default(), &schedule);
    }
}

/// Ada's phone is full, and another talk takes the place of hers on it. It is as full as it was, nobody hears of a second
/// fault, and what it lacks of the new talk is still asked for at once.
#[test]
fn a_full_device_is_the_same_one_for_the_next_talk() {
    let sat = [
        Open(Ada),
        Open(Bo),
        Device(Ada, Unkept(NoRoom)),
        Act(Ada, Sits),
    ];
    let full = System::new(Post::default()).run(sat).settle();
    let system = full.run([Act(Bo, Sits)]);
    let talk = |who| match &system.model(who).stage {
        room::Stage::Room(talk) => (**talk).clone(),
        room::Stage::Door => panic!("{who:?} sat down"),
    };
    let refused = || Ok(Reach::Failed(Fault::Refused(NoRoom)));
    assert_eq!(
        (talk(Ada).device(), talk(Bo).device()),
        (refused(), Ok(Reach::Here))
    );

    let next = talk(Bo).on_the_device_of(&talk(Ada));
    assert_eq!(next.device(), refused());
    let asked = |talk: &Live<room::State>| match talk.sources().get(&Slot::Store(Holder::Device)) {
        Some(Source::Store(telling)) => telling.syncing.clone(),
        other => panic!("a device is always told something: {other:?}"),
    };
    assert!(matches!(asked(&talk(Ada)), Syncing::Listen { .. }));
    assert!(matches!(asked(&next), Syncing::Send { .. }));
    assert_eq!(asked(&next), asked(&talk(Bo)));
}
