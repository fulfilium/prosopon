//! Answers that are kept on a device, signed, and judged by a server that can say no.

#[path = "worlds/desk.rs"]
mod desk;

use std::collections::{BTreeMap, BTreeSet};

use desk::Do::{Answers, TakesBack};
use desk::Happen::{Admits, Asks, Restores, Saves};
use desk::Says::{No, Nothing, Yes};
use desk::Who::{Laptop, Phone, Tab};
use desk::{PLACES, Server, WAIT, Who, desk as at_desk, shown};
use prodrome::event::Hash;
use proptest::prelude::*;
use simulator::prelude::*;
use simulator::{MoveOf, System, schedules};
use viewtree::live::{Fault, Reach};
use viewtree::state::{Kept, Said, Standing};

type Schedule = Vec<MoveOf<Server>>;

fn any() -> impl Strategy<Value = Schedule> {
    let id = || prop::sample::select(&["rent", "tea"] as &'static [_]);
    let at = || 1..100_000u64;
    let does = prop_oneof![
        4 => (id(), prop::sample::select(&[Yes, No] as &'static [_]), at())
            .prop_map(|(id, says, at)| Answers(id, says, at)),
        1 => at().prop_map(TakesBack),
    ];
    let happens = prop_oneof![
        4 => (id(), 1..4i64).prop_map(|(id, amount)| Asks(id, amount)),
        2 => prop::sample::select(PLACES).prop_map(Admits),
        1 => Just(Saves),
        1 => Just(Restores),
    ];
    let own = prop_oneof![
        3 => (prop::sample::select(PLACES), does).prop_map(|(who, act)| Act(who, act)),
        1 => happens.prop_map(Happens),
    ];
    schedules(PLACES, own, 40)
}

/// Both devices are admitted, there is one request, and every page has read it.
fn asked() -> System<Server> {
    let begins = [
        Happens(Admits(Phone)),
        Happens(Admits(Laptop)),
        Happens(Asks("rent", 1)),
        Open(Phone),
        Open(Tab),
        Open(Laptop),
    ];
    System::new(Server::new()).run(begins).settle()
}

/// Where each answer of a page stands, by the name of the change.
fn standings(system: &System<Server>, who: Who) -> BTreeMap<Hash, Standing> {
    let page = system.model(who);
    let own = page.asked().own.values().flatten();
    own.map(|(key, written)| {
        let name = Hash::new(&key.0).expect("a write is named by its change");
        (name, written.standing.clone())
    })
    .collect()
}

fn said(standing: &Standing) -> Said {
    standing
        .others
        .get(&at_desk())
        .cloned()
        .unwrap_or(Said::NotYet)
}

/// Everybody is admitted, every device keeps, every page is open and everything has arrived.
fn ends(system: System<Server>) -> System<Server> {
    let keeps = PLACES.iter().map(|&who| Device(who, Kept));
    let admits = [Happens(Admits(Phone)), Happens(Admits(Laptop))];
    let opens = PLACES.iter().map(|&who| Open(who));
    let moves: Vec<_> = keeps.chain(admits).chain(opens).collect();
    system.settle().run(moves).settle()
}

/// Law 1. An answer shows in the step in which it was given.
fn shows_at_once(mut system: System<Server>, schedule: &[MoveOf<Server>]) {
    for happens in schedule {
        let before: BTreeMap<_, _> = system
            .pages()
            .map(|(who, page)| (who, shown(page).clone()))
            .collect();
        system = system.run([happens.clone()]);
        if let Act(who, Answers(id, says, _)) = happens
            && let Some(was) = before.get(who).and_then(|shown| shown.get(*id))
            && was.says == Nothing
        {
            assert_eq!(system.model(*who).says(id), Some(*says), "{who:?}");
        }
    }
}

/// Law 2, for what the desk refused: the page that shows the answer has the words.
fn says_why(system: System<Server>, schedule: &[MoveOf<Server>]) {
    let end = ends(system.run(schedule.iter().cloned()));
    let refused = &end.world().refused;
    for &who in PLACES {
        for (name, standing) in standings(&end, who) {
            if let Some(words) = refused.get(&name) {
                let words = words.clone();
                assert_eq!(said(&standing), Said::Refused { words }, "{who:?}");
            }
        }
    }
}

/// Laws 2 and 6, for what the desk took: once a page is open on a network, the desk has every answer that the device of
/// the page has, whatever backup the desk began again from.
fn arrives(system: System<Server>, schedule: &[MoveOf<Server>]) {
    let mut kept = BTreeSet::new();
    let mut system = system;
    for happens in schedule {
        system = system.run([happens.clone()]);
        let whos: Vec<_> = system.pages().map(|(who, _)| who).collect();
        for who in whos {
            let has = standings(&system, who)
                .into_iter()
                .filter(|(_, standing)| standing.device == Kept::Has);
            kept.extend(has.map(|(name, _)| name));
        }
    }
    let end = ends(system);
    for name in kept {
        assert!(end.world().holds(&name), "{name} was kept");
    }
}

/// Laws 3 and 4. A request is closed by one answer for good, over the amount that its writer saw.
fn acts_once_on_what_was_seen(mut system: System<Server>, schedule: &[MoveOf<Server>]) {
    let mut closed = system.world().closed.clone();
    let mut saw = BTreeMap::new();
    for happens in schedule.iter().cloned() {
        let act = match &happens {
            Act(who, Answers(id, ..)) if system.pages().any(|(open, _)| open == *who) => {
                let page = system.model(*who);
                let amount = shown(page).get(*id).map(|asked| asked.amount);
                let before = standings(&system, *who);
                amount.map(|amount| (*who, amount, before))
            }
            _ => None,
        };
        system = system.run([happens]);
        if let Some((who, amount, before)) = act {
            let made = standings(&system, who);
            let new = made.into_keys().filter(|name| !before.contains_key(name));
            saw.extend(new.map(|name| (name, amount)));
        }
        for (id, was) in &closed {
            assert_eq!(system.world().closed.get(id), Some(was), "{id}");
        }
        closed = system.world().closed.clone();
    }
    // What was still on its way is judged too.
    let end = ends(system);
    let last = &end.world().closed;
    for (id, was) in &closed {
        assert_eq!(last.get(id), Some(was), "{id}");
    }
    for (id, closed) in last {
        if let Some(amount) = saw.get(&closed.by) {
            assert_eq!(closed.amount, *amount, "{id}");
        }
    }
}

/// Law 5. The desk never acts on an answer that was taken back within the wait.
fn takes_back(mut system: System<Server>, schedule: &[MoveOf<Server>]) {
    let mut given = BTreeMap::<Who, (Hash, i64)>::new();
    let mut back = Vec::new();
    for happens in schedule {
        let act = match happens {
            Act(who, does) if system.pages().any(|(open, _)| open == *who) => {
                Some((*who, *does, standings(&system, *who)))
            }
            Open(who) | Close(who) => {
                given.remove(who);
                None
            }
            _ => None,
        };
        system = system.run([happens.clone()]);
        let Some((who, does, before)) = act else {
            continue;
        };
        let made = standings(&system, who);
        let new = made.into_keys().find(|name| !before.contains_key(name));
        match (does, new) {
            (Answers(..), Some(name)) => {
                given.insert(who, (name, system.now()));
            }
            (TakesBack(_), Some(_)) => {
                let taken = given.remove(&who);
                back.extend(taken.filter(|(_, at)| system.now() < at + WAIT));
            }
            (Answers(..) | TakesBack(_), None) => {}
        }
    }
    let end = ends(system);
    for (name, _) in back {
        assert!(!end.world().holds(&name), "the desk has {name}");
    }
}

/// Law 7. While a page is open, no answer of it goes back to where it stood before.
fn goes_forward(mut system: System<Server>, schedule: &[MoveOf<Server>]) {
    let mut stood = BTreeMap::<Who, BTreeMap<Hash, Standing>>::new();
    for happens in schedule {
        if let Open(who) | Close(who) = happens {
            stood.remove(who);
        }
        system = system.run([happens.clone()]);
        let open: Vec<_> = system.pages().map(|(who, _)| who).collect();
        for who in open {
            let now = standings(&system, who);
            for (name, was) in stood.get(&who).into_iter().flatten() {
                let is = &now[name];
                assert!(is.device >= was.device, "{who:?}, {name}");
                assert!(said(is) >= said(was), "{who:?}, {name}");
            }
            stood.insert(who, now);
        }
    }
}

/// Law 8. A page that opens with no network shows what the last page of its device showed when the device had all of it,
/// and an answer that was given with no network.
fn opens_as_it_was(system: System<Server>, schedule: &[MoveOf<Server>]) {
    let system = system.run(schedule.iter().cloned());
    let keeps = [Open(Phone), Device(Phone, Kept)];
    let system = system.run(keeps).settle();
    let answers = Act(Phone, Answers("rent", Yes, 100_000));
    let system = system.run([Cut(Phone), answers, Arrive(Keep(Phone))]);
    let was = shown(system.model(Phone)).clone();
    let opens = [Close(Phone), Wait(86_400_000), Open(Phone)];
    let system = system.run(opens);
    assert_eq!(shown(system.model(Phone)), &was);
}

/// Law 9. When everything has arrived, a request that is open can be answered, whatever was refused before.
fn can_be_answered(system: System<Server>, schedule: &[MoveOf<Server>]) {
    let mut end = ends(system.run(schedule.iter().cloned()));
    let asked: Vec<_> = ["rent", "tea"]
        .into_iter()
        .filter(|id| shown(end.model(Phone)).contains_key(*id))
        .collect();
    for id in asked {
        if !end.world().closed.contains_key(id) {
            end = end.run([Act(Phone, Answers(id, Yes, 100_000))]).settle();
        }
        let closed = &end.world().closed;
        assert!(closed.contains_key(id), "{id} is open for good");
    }
}

/// Law 10. An answer of an open page that was refused, and that the page has had time to hear of, closes no request
/// later.
fn stays_refused(system: System<Server>, before: &[MoveOf<Server>], after: &[MoveOf<Server>]) {
    let told = system.run(before.iter().cloned()).settle();
    let answers = told.pages().flat_map(|(who, _)| standings(&told, who));
    let refused: BTreeSet<_> = answers
        .map(|(name, _)| name)
        .filter(|name| told.world().refused.contains_key(name))
        .collect();
    let end = ends(told.run(after.iter().cloned()));
    for (id, closed) in &end.world().closed {
        assert!(!refused.contains(&closed.by), "{id} was closed by a no");
    }
}

proptest! {
    // Each run signs and checks some dozens of letters. `PROPTEST_CASES` still asks for more.
    #![proptest_config(ProptestConfig::with_cases(ProptestConfig::default().cases.div_ceil(16)))]

    #[test]
    fn an_answer_shows_at_once(schedule in any()) {
        shows_at_once(System::new(Server::new()), &schedule);
        shows_at_once(asked(), &schedule);
    }

    #[test]
    fn what_a_device_kept_arrives(schedule in any()) {
        arrives(System::new(Server::new()), &schedule);
        arrives(asked(), &schedule);
    }

    #[test]
    fn a_request_is_closed_once_over_what_was_seen(schedule in any()) {
        acts_once_on_what_was_seen(System::new(Server::new()), &schedule);
        acts_once_on_what_was_seen(asked(), &schedule);
    }

    #[test]
    fn where_an_answer_stands_never_goes_back(schedule in any()) {
        goes_forward(System::new(Server::new()), &schedule);
        goes_forward(asked(), &schedule);
    }

    #[test]
    fn a_page_opens_without_a_network_as_it_was(mut schedule in any()) {
        schedule.retain(|happens| !matches!(happens, Device(..)));
        opens_as_it_was(System::new(Server::new()), &schedule);
        opens_as_it_was(asked(), &schedule);
    }
}

/// A desk from a backup learns its own lost change of the amount from a page that had read it.
#[test]
fn a_desk_from_a_backup_gets_its_own_amount_again() {
    let end = asked()
        .run([Happens(Saves), Happens(Asks("rent", 2))])
        .settle()
        .run([Happens(Restores)]);
    assert_eq!(end.world().amount("rent"), Some(1));
    assert_eq!(ends(end).world().amount("rent"), Some(2));
}

/// The laws below fail today, each with the shortest schedule that shows it. `docs/kept-signed-judged.md` says
/// what is missing. When the library has it, each becomes a law of any schedule, as those above.
#[test]
#[should_panic(expected = "Laptop")]
fn who_answers_second_does_not_read_why_it_was_refused() {
    let second = [
        Act(Phone, Answers("rent", Yes, 1)),
        Act(Laptop, Answers("rent", No, 2)),
    ];
    says_why(asked(), &second);
}

#[test]
#[should_panic(expected = "Phone")]
fn who_answered_over_an_old_amount_does_not_read_why_it_was_refused() {
    let old = [
        Happens(Asks("rent", 2)),
        Act(Phone, Answers("rent", Yes, 1)),
    ];
    says_why(asked(), &old);
}

#[test]
#[should_panic(expected = "the desk has")]
fn what_was_taken_back_at_once_arrives() {
    let back = [
        Act(Phone, Answers("rent", Yes, 1)),
        Act(Phone, TakesBack(2)),
    ];
    takes_back(asked(), &back);
}

/// The page does not hear of the refusal, so it still shows the first answer and takes no other.
#[test]
#[should_panic(expected = "rent is open for good")]
fn a_request_whose_answer_was_refused_cannot_be_answered_again() {
    let old = [
        Happens(Asks("rent", 2)),
        Act(Phone, Answers("rent", Yes, 1)),
    ];
    can_be_answered(asked(), &old);
}

/// The page takes a second answer here, over the right amount. It rests on the first, and is refused with it.
#[test]
#[should_panic(expected = "rent is open for good")]
fn a_second_answer_rests_on_the_refused_one() {
    let old = [
        Happens(Asks("rent", 2)),
        Act(Phone, Answers("rent", Yes, 1)),
        Act(Phone, TakesBack(2)),
    ];
    can_be_answered(asked(), &old);
}

/// The desk forgets with its store that it said no, and the amount is again what it was when the answer was given.
#[test]
#[should_panic(expected = "rent was closed by a no")]
fn a_desk_from_a_backup_pays_what_it_refused() {
    let before = [
        Happens(Saves),
        Happens(Asks("rent", 2)),
        Act(Phone, Answers("rent", Yes, 1)),
    ];
    let after = [Happens(Restores), Wait(1), Happens(Asks("rent", 1))];
    stays_refused(asked(), &before, &after);
}

/// The one answer that the phone's page has, where it stands, and where the page has the desk.
fn stands(system: &System<Server>) -> (Kept, Said, Reach<String>) {
    let all: Vec<_> = standings(system, Phone).into_values().collect();
    let [standing] = all.as_slice() else {
        panic!("one answer was given: {all:?}");
    };
    let desk = system.model(Phone).0.other(&at_desk());
    (
        standing.device,
        said(standing),
        desk.expect("the shelf reads"),
    )
}

/// What a person would say of an answer, and what the library says. That it can still be taken back, and that the desk
/// said no, have no line here: the first is not in the library, and the second is the law above that fails.
#[test]
fn what_a_person_says_of_an_answer_is_read_off_its_standing() {
    use viewtree::state::Kept::{Has, NotYet};
    let answers = Act(Phone, Answers("rent", Yes, 1));
    let letter = Request(Phone, 0);

    // It is on my phone, and it has not gone out: the desk is out of reach.
    let away = asked().run([Cut(Phone), answers.clone(), Arrive(Keep(Phone))]);
    assert_eq!(
        stands(&away),
        (Has, Said::NotYet, Reach::Failed(Fault::Away))
    );
    assert!(!away.on_their_way().any(|parcel| parcel == letter));

    // It is on its way: the same, and a letter is out.
    let out = asked().run([answers.clone(), Arrive(Keep(Phone))]);
    assert_eq!(stands(&out), (Has, Said::NotYet, Reach::Here));
    assert!(out.on_their_way().any(|parcel| parcel == letter));

    // The desk has it.
    assert_eq!(stands(&out.settle()), (Has, Said::Has, Reach::Here));

    // The desk does not know this phone: a fault of the desk, and the answer is not refused.
    let unknown = [
        Happens(Admits(Laptop)),
        Happens(Asks("rent", 1)),
        Open(Laptop),
        Open(Phone),
    ];
    let words = "The desk does not know this device yet.".to_owned();
    let unknown = System::new(Server::new())
        .run(unknown)
        .settle()
        .run([answers.clone()])
        .settle();
    assert_eq!(
        (stands(&unknown).0, stands(&unknown).1),
        (Has, Said::NotYet)
    );
    let fault = unknown.model(Phone).0.other(&at_desk());
    assert_eq!(fault, Ok(Reach::Failed(Fault::Refused(words))));

    // The device cannot keep it, and says so as soon as it is asked.
    let full = [
        Cut(Phone),
        Device(Phone, Unkept(NoRoom)),
        answers,
        Arrive(Keep(Phone)),
    ];
    let full = asked().run(full);
    assert_eq!(stands(&full).0, NotYet);
    let device = full.model(Phone).0.device();
    assert_eq!(device, Ok(Reach::Failed(Fault::Refused(NoRoom))));
}
