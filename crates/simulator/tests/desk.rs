//! Answers that are kept on a device, signed, and judged by a server that can say no.

#[path = "worlds/desk.rs"]
mod desk;

use std::collections::{BTreeMap, BTreeSet};

use desk::Do::{Answers, TakesBack};
use desk::Happen::{Admits, Asks, Restores, Saves, Sets};
use desk::Who::{Bo, Laptop, Phone, Tab};
use desk::{PLACES, Server, Who, shown};
use prodrome::event::Hash;
use proptest::prelude::*;
use prosopon::Keeping;
use prosopon_example::desk::Says::{No, Yes};
use prosopon_example::desk::{Desk, UNKNOWN, WAIT};
use prosopon_store::office::{Record, Verdict};
use prosopon_store::server::{SERVER, opening_named};
use prosopon_store::shelf::CameIn;
use simulator::prelude::*;
use simulator::{MoveOf, System, schedules};
use viewtree::live::{Fault, Reach};
use viewtree::state::{Kept, Said, Standing};

type Schedule = Vec<MoveOf<Server>>;

fn any() -> impl Strategy<Value = Schedule> {
    let id = || prop::sample::select(&["rent", "tea"] as &'static [_]);
    let does = prop_oneof![
        4 => (id(), prop::sample::select(&[Yes, No] as &'static [_]))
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

fn keeping() -> impl Strategy<Value = Keeping> {
    prop::sample::select(&[Kept, Unkept(NoRoom), Unkept(Barred)] as &'static [_])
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
            && was.says.is_none()
        {
            assert_eq!(shown(system.model(*who))[*id].says, Some(*says), "{who:?}");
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
/// the page has and that nobody took back, whatever backup the desk began again from.
fn arrives(system: System<Server>, schedule: &[MoveOf<Server>]) {
    let mut kept = BTreeSet::new();
    let mut back = BTreeSet::new();
    let mut system = system;
    for happens in schedule {
        let (after, taken) = step(system, happens.clone());
        system = after;
        // One that a page shows again after it was taken back there is an answer again.
        back.retain(|(name, who)| {
            let open = system.pages().any(|(open, _)| open == *who);
            !open || !standings(&system, *who).contains_key(name)
        });
        if let Act(who, _) = happens {
            back.extend(taken.into_iter().map(|name| (name, *who)));
        }
        let whos: Vec<_> = system.pages().map(|(who, _)| who).collect();
        for who in whos {
            let has = standings(&system, who)
                .into_iter()
                .filter(|(_, standing)| standing.device == Kept::Has);
            kept.extend(has.map(|(name, _)| name));
        }
    }
    let end = ends(system);
    let back = back.into_iter().map(|(name, _)| name).collect();
    for name in kept.difference(&back) {
        assert!(end.world().verdict(name).is_some(), "{name} was kept");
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

/// The system after this step, and the answers that the step took back.
fn step(system: System<Server>, happens: MoveOf<Server>) -> (System<Server>, BTreeSet<Hash>) {
    let who = match happens {
        Act(who, TakesBack) if system.pages().any(|(open, _)| open == who) => who,
        _ => return (system.run([happens]), BTreeSet::new()),
    };
    let had = standings(&system, who).into_keys();
    let system = system.run([happens]);
    let left = standings(&system, who);
    let back = had.filter(|name| !left.contains_key(name)).collect();
    (system, back)
}

/// Law 5. An answer that was taken back never reaches the desk while the page that took it back stays open and no other
/// tab of its device can have ended the wait. In every other order the desk has it only if the pages show it again.
fn takes_back(mut system: System<Server>, schedule: &[MoveOf<Server>]) {
    let tabs = |who| match who {
        Phone | Tab => vec![Phone, Tab],
        Laptop => vec![Laptop],
        Bo => vec![Bo],
    };
    let mut back = Vec::new();
    let mut never = BTreeMap::<Hash, Who>::new();
    for happens in schedule.iter().cloned() {
        if let Open(who) | Close(who) = happens {
            never.retain(|_, of| !tabs(*of).contains(&who));
        }
        let by = match happens {
            Act(who, _) => Some(who),
            _ => None,
        };
        let (after, taken) = step(system, happens);
        system = after;
        let Some(who) = by else { continue };
        back.extend(taken.iter().map(|name| (*name, who)));
        let open = system.pages().filter(|(of, _)| tabs(who).contains(of));
        if open.count() == 1 {
            never.extend(taken.into_iter().map(|name| (name, who)));
        }
    }
    // `ends` opens every page again. A page that is still open first writes down what it took back.
    let keeps = PLACES.iter().map(|&who| Device(who, Kept));
    let end = ends(system.run(keeps.collect::<Vec<_>>()).settle());
    for (name, who) in back {
        if end.world().verdict(&name).is_none() {
            continue;
        }
        assert!(!never.contains_key(&name), "the desk has {name}");
        for tab in tabs(who) {
            let shows = standings(&end, tab).contains_key(&name);
            assert!(shows, "the desk has {name}, and {tab:?} does not say so");
        }
    }
}

/// Law 5 for the person: Undo takes an answer back at once for as long as the wait lasts, on a page that stays in view.
/// It does so whatever the device answers then, and beside another tab that nobody looks at.
fn can_be_taken_back(
    system: System<Server>,
    schedule: &[MoveOf<Server>],
    after: u32,
    [given, undone]: [Keeping; 2],
) {
    let system = ends(system.run(schedule.iter().cloned()));
    let Some(id) = ["rent", "tea"].into_iter().find(|id| {
        let asked = shown(system.model(Phone)).get(*id);
        asked.is_some_and(|asked| asked.says.is_none())
    }) else {
        return;
    };
    let was = shown(system.model(Phone)).clone();
    let before = standings(&system, Phone);
    let answers = Act(Phone, Answers(id, Yes));
    let system = system.run([Hide(Tab), Show(Phone), Device(Phone, given), answers]);
    let given: Vec<_> = standings(&system, Phone)
        .into_keys()
        .filter(|name| !before.contains_key(name))
        .collect();
    let [name] = given.as_slice() else {
        panic!("one answer was given: {given:?}");
    };
    let undoes = [Wait(after), Device(Phone, undone), Act(Phone, TakesBack)];
    let system = system.run(undoes);
    assert_eq!(shown(system.model(Phone)), &was);
    let end = ends(system);
    assert!(end.world().verdict(name).is_none(), "the desk has {name}");
    assert!(!standings(&end, Phone).contains_key(name), "{name} is back");
}

/// Law 7. While a page is open, no answer of it goes back to where it stood before. One that is gone was still waiting,
/// because it was taken back.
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
                let Some(is) = now.get(name) else {
                    assert_eq!(said(was), Said::Waits, "{who:?}, {name}");
                    continue;
                };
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

/// The objects that the device of `who` keeps. An earlier program has none of the device's notes.
fn texts(system: &System<Server>, who: Who) -> impl Iterator<Item = String> {
    let things = system.things(who).into_iter();
    let texts = things.filter_map(|thing| String::from_utf8(thing.bytes().to_vec()).ok());
    let notes = ["has ", "no ", "waits "];
    texts.filter(move |text| !notes.iter().any(|note| text.starts_with(note)))
}

/// Bo's answer to `asked`, before Bo's device has signed it.
fn unsigned_of_bo() -> Vec<String> {
    let opens = [Close(Tab), Happens(Admits(Bo)), Open(Bo), Device(Bo, Kept)];
    let answers = Act(Bo, Answers("rent", Yes));
    let system = asked().run(opens).settle();
    let system = system.run([Cut(Bo), answers, Arrive(Keep(Bo))]);
    let answer = texts(&system, Bo).filter(|text| text.contains("Answers("));
    answer.collect()
}

/// The journal of an earlier program, on a phone that has what the phone of `system` has, comes in whole. The page over it
/// shows what the phone's page showed, and the desk gets each answer. A text of another desk, a damaged one and an answer of
/// Bo that nobody signed are left out, and change nothing.
fn comes_in(system: System<Server>, schedule: &[MoveOf<Server>]) {
    let system = system.run(schedule.iter().cloned());
    let keeps = [Open(Phone), Device(Phone, Kept)];
    let system = system.run(keeps).settle();
    let answers = Act(Phone, Answers("rent", Yes));
    let system = system.run([Cut(Phone), answers, Arrive(Keep(Phone))]);
    let (page, refused) = (system.model(Phone), standings(&system, Phone));

    let other = opening_named::<Desk>("another desk").expect("a desk begins");
    let bo = unsigned_of_bo();
    assert_eq!(bo.len(), 1);
    let strange = [other.letter.0.prints, vec!["Answers(".to_owned()], bo].concat();
    let refusals = refused
        .iter()
        .filter_map(|(name, standing)| match said(standing) {
            Said::Refused { words } => Some((name.to_hex(), words)),
            Said::Waits | Said::NotYet | Said::Has => None,
        });
    let mut journal = Record {
        prints: texts(&system, Phone).collect(),
        refused: refusals.collect(),
    };

    let mut moved = System::new(system.world().clone());
    let CameIn::All(roots) = desk::comes_in(&moved, Phone, &journal) else {
        panic!("a text of the phone was left out");
    };
    journal.prints.extend(strange.iter().cloned());
    let left: BTreeSet<_> = strange.into_iter().collect();
    let part = |roots| CameIn::Part {
        roots,
        left: left.clone(),
    };
    let with_strange = desk::comes_in(&moved, Phone, &journal);
    assert_eq!(with_strange, part(roots.clone()));
    assert_eq!(moved.host_keeps(Phone, &roots), Kept);
    let twice = desk::comes_in(&moved, Phone, &journal);
    assert_eq!(twice, part(Vec::new()), "what comes in twice adds nothing");

    let moved = moved.run([Cut(Phone), Open(Phone)]);
    assert_eq!(shown(moved.model(Phone)), shown(page));
    let end = ends(moved.run([Back(Phone)]));
    for (name, standing) in refused {
        match said(&standing) {
            Said::Refused { words: _ } => assert_eq!(standings(&end, Phone)[&name], standing),
            Said::Waits | Said::NotYet | Said::Has => {
                assert!(end.world().verdict(&name).is_some(), "{name:?} is lost");
            }
        }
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
    fn what_was_taken_back_never_arrives(schedule in any()) {
        takes_back(System::new(Server::new()), &schedule);
        takes_back(asked(), &schedule);
    }

    #[test]
    fn an_answer_can_be_taken_back_while_it_waits(
        schedule in any(),
        after in 0..WAIT,
        keeping in [keeping(), keeping()],
    ) {
        can_be_taken_back(System::new(Server::new()), &schedule, after, keeping);
        can_be_taken_back(asked(), &schedule, after, keeping);
    }

    #[test]
    fn a_page_opens_without_a_network_as_it_was(mut schedule in any()) {
        schedule.retain(|happens| !matches!(happens, Device(..)));
        opens_as_it_was(System::new(Server::new()), &schedule);
        opens_as_it_was(asked(), &schedule);
    }

    #[test]
    fn what_an_earlier_program_kept_comes_in(mut schedule in any()) {
        schedule.retain(|happens| !matches!(happens, Device(..)));
        comes_in(asked(), &schedule);
    }
}

/// Ada answers with no network and signs out. Bo signs in on the same phone: Bo's page has none of Ada's answers and sends
/// none. They go when Ada signs in again. The world gives each person a store of their own, as a host does that names the
/// person at `device.open`.
#[test]
fn another_person_on_the_phone_sends_nothing_of_the_first() {
    let answered = asked().run([
        Close(Tab),
        Cut(Phone),
        Act(Phone, Answers("rent", Yes)),
        Arrive(Keep(Phone)),
        Close(Phone),
        Wait(WAIT),
        Happens(Admits(Bo)),
        Open(Bo),
    ]);
    let signed_in = answered.settle();
    assert_eq!(shown(signed_in.model(Bo))["rent"].says, None);
    assert!(standings(&signed_in, Bo).is_empty());
    assert!(signed_in.world().closed().is_empty());
    let again = ends(signed_in.run([Close(Bo), Back(Phone), Open(Phone)]));
    assert!(again.world().closed().contains_key("rent"));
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

/// What a person would say of an answer, and what the library says.
#[test]
fn what_a_person_says_of_an_answer_is_read_off_its_standing() {
    use viewtree::state::Kept::{Has, NotYet};
    let answers = Act(Phone, Answers("rent", Yes));
    let letter = Request(Phone, 0);
    // The device keeps the answer. Then it signs whose the key is, and keeps that signature: this can go to the desk at
    // once, because it says nothing of the answer. When the wait has passed it lets the answer out and signs it.
    let device = Arrive(Keep(Phone));
    let passes = [&device, &device, &Wait(WAIT), &device, &device].map(Clone::clone);

    // It is on my phone, and I can still take it back.
    let waits = asked().run([answers.clone(), device.clone()]);
    assert_eq!(stands(&waits), (Has, Said::Waits, Reach::Here));
    assert!(!waits.on_their_way().any(|parcel| parcel == letter));

    // It is on my phone, and it has not gone out: the desk is out of reach.
    let away = asked()
        .run([Cut(Phone), answers.clone(), device.clone()])
        .run(passes.clone());
    assert_eq!(
        stands(&away),
        (Has, Said::NotYet, Reach::Failed(Fault::Away))
    );
    assert!(!away.on_their_way().any(|parcel| parcel == letter));

    // It is on its way: the same, and a letter is out.
    let out = waits.run(passes.clone());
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
        device.clone(),
    ];
    let full = asked().run(full).run(passes.clone()).run([device]);
    assert_eq!(stands(&full).0, NotYet);
    let device = full.model(Phone).device();
    assert_eq!(device, Ok(Reach::Failed(Fault::Refused(NoRoom))));
}
