//! Answers that are kept on a device, signed, and judged by a server that can say no.

#[path = "worlds/desk.rs"]
mod desk;

use std::collections::{BTreeMap, BTreeSet};

use desk::Do::{Answers, TakesBack};
use desk::Happen::{Admits, Asks, Restores, Saves, Sets};
use desk::Who::{Laptop, Phone, Tab};
use desk::{PLACES, Server, WAIT, Who, shown};
use prodrome::event::Hash;
use proptest::prelude::*;
use prosopon_example::desk::Says::{No, Nothing, Yes};
use prosopon_example::desk::UNKNOWN;
use prosopon_store::office::Verdict;
use prosopon_store::server::SERVER;
use simulator::prelude::*;
use simulator::{MoveOf, System, schedules};
use viewtree::live::{Fault, Reach};
use viewtree::state::{Kept, Said, Standing};

type Schedule = Vec<MoveOf<Server>>;

fn any() -> impl Strategy<Value = Schedule> {
    let id = || prop::sample::select(&["rent", "tea"] as &'static [_]);
    let does = prop_oneof![
        4 => (id(), prop::sample::select(&[Yes, No, Nothing] as &'static [_]))
            .prop_map(|(id, says)| Answers(id, says)),
        1 => Just(TakesBack),
    ];
    let happens = prop_oneof![
        4 => (id(), 1..4i64).prop_map(|(id, amount)| Asks(id, amount)),
        2 => prop::sample::select(PLACES).prop_map(Admits),
        1 => Just(Saves),
        1 => Just(Restores),
        1 => (prop::sample::select(PLACES), -100_000..100_000i64)
            .prop_map(|(who, fast)| Sets(who, fast)),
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
    let own = desk::asked(page).own.values().flatten();
    own.map(|(key, written)| {
        let name = Hash::new(&key.0).expect("a write is named by its change");
        (name, written.standing.clone())
    })
    .collect()
}

fn said(standing: &Standing) -> Said {
    standing.others.get(SERVER).cloned().unwrap_or(Said::NotYet)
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
        if let Act(who, Answers(id, says)) = happens
            && let Some(was) = before.get(who).and_then(|shown| shown.get(*id))
            && was.says == Nothing
        {
            assert_eq!(shown(system.model(*who))[*id].says, *says, "{who:?}");
        }
    }
}

/// Law 2, for what the desk refused: the page that shows the answer has the words.
fn says_why(system: System<Server>, schedule: &[MoveOf<Server>]) {
    let end = ends(system.run(schedule.iter().cloned()));
    for &who in PLACES {
        for (name, standing) in standings(&end, who) {
            if let Some(Verdict::Refuses { words }) = end.world().verdict(&name) {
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
        assert!(end.world().verdict(&name).is_some(), "{name} was kept");
    }
}

/// Law 6, for what the desk said itself. What a backup lacks comes back from the pages, and the desk judges none of it.
/// One order is left in which the desk has a no for a write of its own: it lost an answer that it had taken and what it
/// asked over that answer, and refused the answer when it came again, before it had its own write back. What rests on a
/// refused write is refused in the same words, on the desk and on each page.
fn is_its_own(system: System<Server>, schedule: &[MoveOf<Server>]) {
    let end = ends(system.run(schedule.iter().cloned()));
    let (asks, refused) = (end.world().asks(), end.world().refused());
    for name in asks {
        if let Some(words) = refused.get(name) {
            let mut answers = refused.iter().filter(|(name, _)| !asks.contains(name));
            assert!(answers.any(|(_, said)| said == words), "{name}: {words}");
        }
    }
    let desk = |id| end.world().amount(id);
    for (id, asked) in shown(end.model(Phone)) {
        assert_eq!(Some(asked.amount), desk(id), "{id}");
    }
}

/// Laws 3 and 4. A request is closed by one answer for good, over the amount that its writer saw, and no answer is
/// refused for an amount that its writer did see.
fn acts_once_on_what_was_seen(mut system: System<Server>, schedule: &[MoveOf<Server>]) {
    let mut closed = system.world().closed().clone();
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
            assert_eq!(system.world().closed().get(id), Some(was), "{id}");
        }
        closed = system.world().closed().clone();
    }
    // What was still on its way is judged too.
    let end = ends(system);
    let last = end.world().closed();
    for (id, was) in &closed {
        assert_eq!(last.get(id), Some(was), "{id}");
    }
    for (id, closed) in last {
        if let Some(amount) = saw.get(&closed.by) {
            assert_eq!(closed.amount, *amount, "{id}");
        }
    }
    for (name, amount) in saw {
        if let Some(Verdict::Refuses { words }) = end.world().verdict(&name) {
            assert_ne!(words, format!("The amount is {amount} now."));
            assert_ne!(words, "There is no such request.");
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
            (TakesBack, Some(_)) => {
                let taken = given.remove(&who);
                back.extend(taken.filter(|(_, at)| system.now() < at + WAIT));
            }
            (Answers(..) | TakesBack, None) => {}
        }
    }
    let end = ends(system);
    for (name, _) in back {
        assert!(end.world().verdict(&name).is_none(), "the desk has {name}");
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
/// and an answer that was given with no network. It still does when the device has signed that answer.
fn opens_as_it_was(system: System<Server>, schedule: &[MoveOf<Server>]) {
    let system = system.run(schedule.iter().cloned());
    let keeps = [Open(Phone), Device(Phone, Kept)];
    let system = system.run(keeps).settle();
    let answers = Act(Phone, Answers("rent", Yes));
    let system = system.run([Cut(Phone), answers, Arrive(Keep(Phone))]);
    let was = shown(system.model(Phone)).clone();
    let opens = [Close(Phone), Wait(86_400_000), Open(Phone)];
    let mut system = system.run(opens);
    assert_eq!(shown(system.model(Phone)), &was);
    // The device signs what the page asks for, and keeps the signatures.
    while system.on_their_way().any(|parcel| parcel == Keep(Phone)) {
        system = system.run([Arrive(Keep(Phone))]);
        assert_eq!(shown(system.model(Phone)), &was);
    }
}

/// Law 9. When everything has arrived, a request that is open can be answered, whatever was refused before.
fn can_be_answered(system: System<Server>, schedule: &[MoveOf<Server>]) {
    let mut end = ends(system.run(schedule.iter().cloned()));
    let asked: Vec<_> = ["rent", "tea"]
        .into_iter()
        .filter(|id| shown(end.model(Phone)).contains_key(*id))
        .collect();
    for id in asked {
        if !end.world().closed().contains_key(id) {
            end = end.run([Act(Phone, Answers(id, Yes))]).settle();
        }
        let closed = end.world().closed();
        assert!(closed.contains_key(id), "{id} is open for good");
    }
}

/// Law 10. An answer that an open page says is refused closes no request later. Every device keeps what it is given
/// before the page says so: a no that no device kept is gone with its page, and the write goes to a desk from a backup
/// once more.
fn stays_refused(system: System<Server>, before: &[MoveOf<Server>], after: &[MoveOf<Server>]) {
    let kept = before
        .iter()
        .filter(|happens| !matches!(happens, Device(_, Unkept(..))));
    let told = system.run(kept.cloned()).settle();
    let answers = told.pages().flat_map(|(who, _)| standings(&told, who));
    let refused: BTreeSet<_> = answers
        .filter(|(_, standing)| matches!(said(standing), Said::Refused { .. }))
        .map(|(name, _)| name)
        .collect();
    let end = ends(told.run(after.iter().cloned()));
    for (id, closed) in end.world().closed() {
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
    fn a_page_has_the_words_of_each_refusal(schedule in any()) {
        says_why(System::new(Server::new()), &schedule);
        says_why(asked(), &schedule);
    }

    #[test]
    fn a_request_that_is_open_can_be_answered(schedule in any()) {
        can_be_answered(System::new(Server::new()), &schedule);
        can_be_answered(asked(), &schedule);
    }

    #[test]
    fn what_was_refused_closes_nothing_later(before in any(), after in any()) {
        stays_refused(System::new(Server::new()), &before, &after);
        stays_refused(asked(), &before, &after);
    }

    #[test]
    fn what_a_device_kept_arrives(schedule in any()) {
        arrives(System::new(Server::new()), &schedule);
        arrives(asked(), &schedule);
    }

    #[test]
    fn what_the_desk_asked_comes_back_to_it(schedule in any()) {
        is_its_own(System::new(Server::new()), &schedule);
        is_its_own(asked(), &schedule);
    }

    #[test]
    fn a_request_is_closed_once_over_what_was_seen(schedule in any()) {
        acts_once_on_what_was_seen(System::new(Server::new()), &schedule);
        acts_once_on_what_was_seen(asked(), &schedule);
        // The desk lost its store and has no backup, and the pages have what it asked.
        acts_once_on_what_was_seen(asked().run([Happens(Restores)]), &schedule);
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

/// A desk from a backup learns its own lost change of the amount from a page that had read it. The judge, who would refuse
/// a page that asks, is not asked about it.
#[test]
fn a_desk_from_a_backup_gets_its_own_amount_again() {
    let end = asked()
        .run([Happens(Saves), Happens(Asks("rent", 2))])
        .settle()
        .run([Happens(Restores)]);
    assert_eq!(end.world().amount("rent"), Some(1));
    assert_eq!(ends(end).world().amount("rent"), Some(2));
}

/// Law 5 needs a write that waits before it goes out. The library has none yet: an undo writes an inverse, which comes
/// after the answer. `docs/kept-signed-judged.md` says what is missing.
#[test]
#[should_panic(expected = "the desk has")]
fn what_was_taken_back_at_once_arrives() {
    let back = [Act(Phone, Answers("rent", Yes)), Act(Phone, TakesBack)];
    takes_back(asked(), &back);
}

/// The one answer that the phone's page has, where it stands, and where the page has the desk.
fn stands(system: &System<Server>) -> (Kept, Said, Reach<String>) {
    let all: Vec<_> = standings(system, Phone).into_values().collect();
    let [standing] = all.as_slice() else {
        panic!("one answer was given: {all:?}");
    };
    let desk = system.model(Phone).other(SERVER);
    (
        standing.device,
        said(standing),
        desk.expect("the shelf reads"),
    )
}

/// What a person would say of an answer, and what the library says. That it can still be taken back has no line here:
/// it is not in the library.
#[test]
fn what_a_person_says_of_an_answer_is_read_off_its_standing() {
    use viewtree::state::Kept::{Has, NotYet};
    let answers = Act(Phone, Answers("rent", Yes));
    let letter = Request(Phone, 0);
    // The device keeps the answer, then signs it.
    let keeps = Arrive(Keep(Phone));
    let signs = Arrive(Keep(Phone));

    // It is on my phone, and it has not gone out: the desk is out of reach.
    let away = asked().run([Cut(Phone), answers.clone(), keeps.clone(), signs.clone()]);
    assert_eq!(
        stands(&away),
        (Has, Said::NotYet, Reach::Failed(Fault::Away))
    );
    assert!(!away.on_their_way().any(|parcel| parcel == letter));

    // It is on its way: the same, and a letter is out.
    let out = asked().run([answers.clone(), keeps.clone(), signs.clone()]);
    assert_eq!(stands(&out), (Has, Said::NotYet, Reach::Here));
    assert!(out.on_their_way().any(|parcel| parcel == letter));

    // The desk has it.
    assert_eq!(stands(&out.settle()), (Has, Said::Has, Reach::Here));

    // The desk said no, and why.
    let changed = asked()
        .run([Cut(Phone), answers.clone(), Happens(Asks("rent", 2))])
        .settle();
    let words = "The amount is 2 now.".to_owned();
    assert_eq!(
        stands(&changed),
        (Has, Said::Refused { words }, Reach::Here)
    );

    // The desk began again from a backup that does not know this phone: a fault of the desk, and the answer is not
    // refused.
    let words = UNKNOWN.to_owned();
    let unknown = asked().run([Happens(Restores), answers.clone()]).settle();
    assert_eq!(
        (stands(&unknown).0, stands(&unknown).1),
        (Has, Said::NotYet)
    );
    let fault = unknown.model(Phone).other(SERVER);
    assert_eq!(fault, Ok(Reach::Failed(Fault::Refused(words))));

    // The device cannot keep it: neither the answer nor, once it is signed, the answer with its signature.
    let full = [
        Cut(Phone),
        Device(Phone, Unkept(NoRoom)),
        answers,
        keeps.clone(),
        signs,
        keeps,
    ];
    let full = asked().run(full);
    assert_eq!(stands(&full).0, NotYet);
    let device = full.model(Phone).device();
    assert_eq!(device, Ok(Reach::Failed(Fault::Refused(NoRoom))));
}
