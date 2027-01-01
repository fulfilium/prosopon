//! What the help shows is what the keys do, whatever lists are joined, and what the list means with no page is what the
//! page does; and the list of an application with three places, written once.

use components::{Can, Keyboard, Offers, Pressed, Switch, Verb, offers};
use proptest::prelude::*;
use viewtree::Stroke::{Char, Ctrl, Down, Enter, Escape};
use viewtree::node::el;
use viewtree::{Beat, Node, Stroke, Struck, Tag};

#[derive(Debug, Clone, PartialEq, Eq)]
enum Msg<A> {
    Did(A),
    Keys(Pressed<Msg<A>>),
}

/// What the last of some keys pressed one after another did.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Heard<A> {
    Did(A),
    /// Nothing, and the line says why.
    Refused(String),
    /// Nothing yet, or nothing: a second key is awaited, or the wait for one is over.
    Turned,
    Browser,
}

fn step<A: Clone + 'static>(
    keyboard: &mut Keyboard,
    offers: &Offers<Msg<A>>,
    stroke: Stroke,
) -> Heard<A> {
    hear(keyboard, offers, Struck::once(stroke))
}

fn hear<A: Clone + 'static>(
    keyboard: &mut Keyboard,
    offers: &Offers<Msg<A>>,
    struck: Struck,
) -> Heard<A> {
    let page = keyboard.with_sheet(offers.clone(), Msg::Keys, |_| el(Tag::Div));
    let Node::Element(page) = page else {
        unreachable!("an element is drawn")
    };
    match page.on[0].answer(struck.print()) {
        None => Heard::Browser,
        Some(Msg::Did(_)) => panic!("a message that no keyboard heard"),
        Some(Msg::Keys(pressed)) => match keyboard.heard(pressed) {
            Some(Msg::Did(did)) => Heard::Did(did),
            Some(Msg::Keys(_)) => panic!("a message inside a message"),
            None => {
                let said = keyboard.over(offers.clone(), Msg::Keys).said().words();
                said.split_once(": ")
                    .map_or(Heard::Turned, |(_, why)| Heard::Refused(why.to_owned()))
            }
        },
    }
}

fn press<A: Clone + 'static>(
    keyboard: &Keyboard,
    offers: &Offers<Msg<A>>,
    way: &[Stroke],
) -> Heard<A> {
    press_and_hold(keyboard, offers, way).0
}

/// What the last key of `way` did, and what it does next while it is held.
fn press_and_hold<A: Clone + 'static>(
    keyboard: &Keyboard,
    offers: &Offers<Msg<A>>,
    way: &[Stroke],
) -> (Heard<A>, Heard<A>) {
    let mut keyboard = keyboard.clone();
    let did = way.iter().fold(Heard::Browser, |_, &stroke| {
        step(&mut keyboard, offers, stroke)
    });
    let last = Struck::once(way[way.len() - 1]);
    let beat = Beat::Again;
    (did, hear(&mut keyboard, offers, Struck { beat, ..last }))
}

const VERBS: [Verb; 7] = [
    Verb::NEXT,
    Verb::new("Jump", &[Char('j')]),
    Verb::new("Go to", &[Char('g'), Ctrl('g')]),
    Verb::new("Top", &[Char('g')]),
    Verb::new("Play", &[Char(' '), Enter]),
    Verb::new("Find", &[Ctrl('k'), Char('/')]),
    Verb::new("Leave", &[]),
];
const STROKES: [Stroke; 10] = [
    Char('j'),
    Down,
    Char('g'),
    Ctrl('g'),
    Char(' '),
    Enter,
    Ctrl('k'),
    Char('/'),
    Char('q'),
    Escape,
];

/// A list as the macro could write it: no key twice. `deep` lets an action open a second list.
fn list(deep: bool) -> BoxedStrategy<Offers<Msg<u32>>> {
    let kind = if deep { 0..3u32 } else { 0..2 };
    let entry = (0..VERBS.len(), kind, any::<u32>());
    let inner = if deep {
        list(false)
    } else {
        Just(offers![]).boxed()
    };
    (prop::collection::vec(entry, 0..6), inner)
        .prop_map(|(entries, inner)| {
            let mut offers = Vec::new();
            for (verb, kind, n) in entries {
                let verb = VERBS[verb];
                let mut with: Vec<Verb> = offers.iter().map(|(verb, _)| *verb).collect();
                with.push(verb);
                if std::panic::catch_unwind(|| components::offers::check(&with)).is_err() {
                    continue;
                }
                let can = match kind {
                    0 => Can::now(Msg::Did(n)),
                    1 => Can::not(format!("no {n}")),
                    _ => Can::from(inner.clone()),
                };
                offers.push((verb, can));
            }
            Offers::checked(offers)
        })
        .boxed()
}

/// What the list alone says of one key, or of a second one that its first key asks for. `None` where the list says
/// nothing of the two, which is then the page's own matter.
fn reading(offers: &Offers<Msg<u32>>, way: &[Stroke]) -> Option<Heard<u32>> {
    let said = |(_, can): (Verb, &Can<Msg<u32>>)| match can {
        Can::Now(does) => match does.call(viewtree::Moment(0)) {
            Msg::Did(n) => Heard::Did(n),
            Msg::Keys(_) => panic!("a keyboard's message in a list"),
        },
        Can::Not(why) => Heard::Refused(why.clone()),
        Can::Then(_) => Heard::Turned,
    };
    match *way {
        [key] => Some(offers.answer(key).map_or(Heard::Browser, said)),
        [first, second] => match offers.answer(first)? {
            (_, Can::Then(next)) => match (next.answer(second), second) {
                (Some(found), _) => Some(said(found)),
                (None, Stroke::Ctrl(_)) => Some(offers.answer(second).map_or(Heard::Browser, said)),
                (None, _) => None,
            },
            (_, Can::Now(_) | Can::Not(_)) => None,
        },
        _ => None,
    }
}

type Listed = Vec<(String, Vec<Vec<Stroke>>, Heard<u32>)>;

fn listed(keyboard: &Keyboard, offers: &Offers<Msg<u32>>) -> Listed {
    let keys = keyboard.over(offers.clone(), Msg::Keys);
    let rows = keys.rows().into_iter();
    rows.map(|row| {
        let heard = match row.can {
            Err(why) => Heard::Refused(why.to_owned()),
            Ok(does) => match does.call(viewtree::Moment(0)) {
                Msg::Keys(pressed) => match keyboard.clone().heard(pressed) {
                    Some(Msg::Did(did)) => Heard::Did(did),
                    other => panic!("{other:?}"),
                },
                Msg::Did(_) => panic!("a message that no keyboard heard"),
            },
        };
        (row.words, row.keys, heard)
    })
    .collect()
}

proptest! {
    #[test]
    fn what_the_sheet_lists_and_the_list_alone_says_is_what_the_keys_do(
        near in list(true), far in list(true), letters in any::<bool>().prop_map(Switch::from),
    ) {
        let keyboard = Keyboard::new(letters);
        let offers = near.then(far);
        let listed = listed(&keyboard, &offers);
        for (words, ways, does) in &listed {
            for way in ways {
                prop_assert_eq!(&press(&keyboard, &offers, way), does, "{}: {:?}", words, way);
                if letters == Switch::Off {
                    prop_assert!(!matches!(way[0], Char(c) if c != ' '), "{:?} is a letter", way);
                }
            }
        }
        // And nothing else acts or refuses.
        let twice = STROKES.iter().flat_map(|&a| STROKES.iter().map(move |&b| vec![a, b]));
        for way in STROKES.iter().map(|&a| vec![a]).chain(twice) {
            let has = |way: &[Stroke]| listed.iter().find(|(_, ways, _)| ways.iter().any(|w| w == way));
            // A chord in the middle of a wait is the page's own.
            let own = || has(&way[1..]).filter(|_| matches!(way[1..], [Ctrl(_)]));
            let opened = way.len() == 1 || press(&keyboard, &offers, &way[..1]) == Heard::Turned;
            let row = has(&way).or_else(|| own().filter(|_| opened));
            let found = row.is_some();
            let (heard, held) = press_and_hold(&keyboard, &offers, &way);
            // With every key heard, the list means the same with no page.
            if letters == Switch::On
                && let Some(read) = reading(&offers, &way)
            {
                prop_assert_eq!(&read, &heard, "{:?} read with no page", way);
            }
            if opened {
                // A held key goes on with the action it did, if that is one that goes on, and with no other.
                let goes_on = row.is_some_and(|(words, _, _)| words.ends_with("Next"));
                let on = goes_on && matches!(heard, Heard::Did(_));
                prop_assert_eq!(&held, if on { &heard } else { &Heard::Browser }, "{:?} held", way);
            }
            let acts = opened && matches!(heard, Heard::Did(_) | Heard::Refused(_));
            prop_assert_eq!(acts, found, "{:?} {:?}", way, heard);
        }
    }

    #[test]
    fn joined_lists_answer_as_the_nearest_that_has_the_key(a in list(true), b in list(true), c in list(true)) {
        let keyboard = Keyboard::default();
        let near = press_each(&keyboard, &a);
        let far = press_each(&keyboard, &b);
        let joined = press_each(&keyboard, &a.clone().then(b.clone()));
        for ((near, far), joined) in near.into_iter().zip(far).zip(joined) {
            prop_assert_eq!(joined, if near == Heard::Browser { far } else { near });
        }
        let left = a.clone().then(b.clone()).then(c.clone());
        let right = a.clone().then(b.then(c));
        prop_assert_eq!(listed(&keyboard, &left), listed(&keyboard, &right));
        prop_assert_eq!(listed(&keyboard, &a.clone().then(offers![])), listed(&keyboard, &a));
        prop_assert_eq!(listed(&keyboard, &Offers::default().then(a.clone())), listed(&keyboard, &a));
    }
}

fn press_each(keyboard: &Keyboard, offers: &Offers<Msg<u32>>) -> Vec<Heard<u32>> {
    let one = |&stroke| press(keyboard, offers, &[stroke]);
    STROKES.iter().map(one).collect()
}

/// The list of an application with a list of letters, a page of settings and places to go to.
mod application {
    use super::*;

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum Act {
        Row(i8),
        Open,
        Leave,
        Write,
        Done,
        Assign,
        Undo,
        Redo,
        Search,
        Commands,
        Go(Place),
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Place {
        Letters,
        Notes,
        Settings,
    }

    const WRITE: Verb = Verb::new("Write a comment", &[Char('c')]);
    const DONE: Verb = Verb::new("Mark as done", &[Char('x')]);
    const ASSIGN: Verb = Verb::new("Assign", &[Char('a')]);
    const GO_TO: Verb = Verb::new("Go to", &[Char('g')]);
    const LETTERS: Verb = Verb::new("Letters", &[Char('l')]);
    const NOTES: Verb = Verb::new("Notes", &[Char('n')]);
    const SETTINGS: Verb = Verb::new("Settings", &[Char('s')]);

    /// What can be done at a place, `undone` being whether there is a step to take back.
    fn offers(at: Place, undone: bool) -> Offers<Msg<Act>> {
        let now = |act| Can::now(Msg::Did(act));
        let everywhere = offers![
            Verb::NEXT => now(Act::Row(1)),
            Verb::PREVIOUS => now(Act::Row(-1)),
            Verb::OPEN => now(Act::Open),
            Verb::BACK => now(Act::Leave),
            WRITE => now(Act::Write),
            DONE => now(Act::Done),
            Verb::UNDO => if undone { now(Act::Undo) } else { Can::not("Nothing to undo") },
            Verb::REDO => now(Act::Redo),
            Verb::SEARCH => now(Act::Search),
            Verb::NEW => now(Act::Go(Place::Notes)),
            Verb::CLOSE => now(Act::Leave),
            Verb::COMMANDS => now(Act::Commands),
            GO_TO => offers![
                LETTERS => now(Act::Go(Place::Letters)),
                NOTES => now(Act::Go(Place::Notes)),
                SETTINGS => now(Act::Go(Place::Settings)),
            ],
        ];
        match at {
            Place::Letters | Place::Notes => offers![ASSIGN => now(Act::Assign)].then(everywhere),
            // Settings are nobody's to do, so there is no `a` here, and no words for it in the help.
            Place::Settings => everywhere,
        }
    }

    #[test]
    fn one_list_is_the_keys_the_help_and_the_palette() {
        let keyboard = Keyboard::default();
        let at = |place, way: &[Stroke]| press(&keyboard, &offers(place, false), way);
        for (way, act) in [
            (vec![Char('j')], Act::Row(1)),
            (vec![Char('k')], Act::Row(-1)),
            (vec![Enter], Act::Open),
            (vec![Char('l')], Act::Open),
            (vec![Char('h')], Act::Leave),
            (vec![Char('c')], Act::Write),
            (vec![Char('x')], Act::Done),
            (vec![Char('a')], Act::Assign),
            (vec![Char('U')], Act::Redo),
            (vec![Char('/')], Act::Search),
            (vec![Char('n')], Act::Go(Place::Notes)),
            (vec![Escape], Act::Leave),
            (vec![Ctrl('k')], Act::Commands),
            (vec![Char('g'), Char('l')], Act::Go(Place::Letters)),
            (vec![Char('g'), Char('s')], Act::Go(Place::Settings)),
        ] {
            assert_eq!(at(Place::Letters, &way), Heard::Did(act), "{way:?}");
        }
        assert_eq!(at(Place::Settings, &[Char('a')]), Heard::Browser);
        let refused = Heard::Refused("Nothing to undo".to_owned());
        assert_eq!(at(Place::Letters, &[Char('u')]), refused);
        // Escape ends a wait for a second key and does nothing else.
        assert_eq!(at(Place::Letters, &[Char('g'), Escape]), Heard::Turned);
        assert_eq!(at(Place::Letters, &[Char('g'), Ctrl('c')]), Heard::Browser);
        // The page's own chord acts in the middle of a wait, and ends it.
        let chord = [Char('g'), Ctrl('k'), Char('j')];
        assert_eq!(at(Place::Letters, &chord[..2]), Heard::Did(Act::Commands));
        assert_eq!(at(Place::Letters, &chord), Heard::Did(Act::Row(1)));

        // The palette's third list is the rows that the words typed choose, each with its message.
        let keys = keyboard.over(offers(Place::Settings, false), Msg::Keys);
        let named = |words: &str| {
            let rows = keys.rows().into_iter();
            rows.filter(|row| row.words.to_lowercase().contains(words))
                .map(|row| (row.words, row.keys))
                .collect::<Vec<_>>()
        };
        let settings = vec![Char('g'), Char('s')];
        assert_eq!(
            named("sett"),
            [("Go to Settings".to_owned(), vec![settings])]
        );
        assert_eq!(named("assign"), []);
    }

    #[test]
    fn a_held_key_that_comes_to_the_end_says_why_once() {
        let row = |row: u32| {
            let next = (row < 3).then(|| Msg::Did(row + 1));
            offers![Verb::NEXT => next.ok_or("This is the last one".to_owned())]
        };
        let mut keyboard = Keyboard::default();
        let once = Struck::once(Down);
        let beats = [Beat::First, Beat::Again, Beat::Again, Beat::Again];
        let mut at = 1;
        let heard = beats.map(|beat| {
            let heard = hear(&mut keyboard, &row(at), Struck { beat, ..once });
            if let Heard::Did(to) = heard {
                at = to;
            }
            heard
        });
        let why = Heard::Refused("This is the last one".to_owned());
        assert_eq!(heard, [Heard::Did(2), Heard::Did(3), why, Heard::Browser]);
    }

    #[test]
    fn the_question_mark_opens_the_help_and_shuts_it_and_nothing_else_acts_under_it() {
        let mut keyboard = Keyboard::default();
        let offers = offers(Place::Letters, false);
        for key in [Char('?'), Escape, Stroke::F1] {
            for (stroke, open) in [(Char('?'), true), (Char('j'), true), (key, false)] {
                step(&mut keyboard, &offers, stroke);
                let page = keyboard.with_sheet(offers.clone(), Msg::Keys, |_| el(Tag::Div));
                let sheet = page.words().contains("What you can do here");
                assert_eq!(sheet, open, "after {stroke:?}");
            }
        }
    }

    #[test]
    fn a_page_without_the_sheet_has_no_help_key_and_goes_on_hearing() {
        let mut keyboard = Keyboard::default();
        let offers = offers(Place::Letters, false);
        // A page with a sheet left it open.
        step(&mut keyboard, &offers, Char('?'));
        let hear = |stroke| {
            let page = keyboard.over(offers.clone(), Msg::Keys).hears(el(Tag::Div));
            let Node::Element(page) = page.node() else {
                unreachable!("an element is drawn")
            };
            page.on[0].answer(Struck::once(stroke).print())
        };
        assert_eq!([Char('?'), Stroke::F1].map(hear), [None, None]);
        assert!(hear(Char('j')).is_some());
    }
}
