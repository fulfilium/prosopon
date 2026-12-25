//! Whose a reading is, at the host's door: a list whose one listener brings the whole of it, with
//! the state each was read at, and whose button asks for it sorted, again at each reading until
//! the sorted list comes or is refused. An ask for the sorted list names the reading that it was
//! made from, and an answer to any other name is dropped. The page may also open with an ask, or
//! with a clock whose every tick asks. The runtime's laws (`still.rs`) hold what follows from a
//! state; here the host finds that state out.

use prodrome_json::FromJson;
use serde::Serialize;
use serde_json::{Value, json};
use viewtree::host::{Host, Hosted};
use viewtree::node::{el, text};
use viewtree::{
    Answerable, Answerer, At, Attr, Frontier, Handle, Node, Program, ReadAt, Source, Subs, Tag,
    Whose,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Slot {
    Rows,
    /// The list sorted, by the length of the reading to sort.
    Sorted(usize),
    More,
    Tick,
}

viewtree::kinded!(Slot: Rows, Sorted, More, Tick);

#[derive(Debug, Clone, FromJson)]
#[serde(tag = "type")]
enum Wired {
    Loading {
        ask: Handle,
    },
    Rows {
        ask: Handle,
        rows: Vec<u8>,
        at: At,
        whose: Whose,
    },
    /// The rows of a source that only the person writes to.
    Own {
        ask: Handle,
        rows: Vec<u8>,
    },
    /// An answer that says nothing of the state it was read at.
    Answered {
        ask: Handle,
        rows: Vec<u8>,
    },
}

impl Frontier for Wired {
    fn at(&self) -> ReadAt {
        match self {
            Wired::Loading { .. } => ReadAt::Unread,
            Wired::Rows { at, whose, .. } => ReadAt::reading(Some(at.clone()), *whose),
            Wired::Own { .. } => ReadAt::Own,
            Wired::Answered { .. } => ReadAt::Unsaid,
        }
    }
}

#[derive(Serialize)]
#[serde(tag = "type")]
enum Told {
    Ask { ask: Handle },
    Wait { ask: Handle },
}

impl Answerable for Told {
    fn answerer(&self) -> Option<Answerer> {
        match self {
            Told::Ask { .. } => None,
            Told::Wait { ask } => Some(Answerer::Clock(*ask)),
        }
    }
}

/// What the page asks for as it opens.
#[derive(Clone, Copy, Default, FromJson)]
enum Opening {
    #[default]
    Nothing,
    /// The sorted list, whose answer asks for more.
    Sorted,
    /// To be told of the time, over and over; each tick asks for the sorted list.
    Clock,
}

#[derive(Clone)]
enum Msg {
    Sort,
    /// Sort once a moment has passed.
    Soon,
    Read(Slot, Option<Vec<u8>>),
}

#[derive(Clone)]
enum Effect {
    Ask(Slot),
    Wait,
}

#[derive(Clone, Default)]
struct Shown {
    rows: Vec<u8>,
    /// The sorted list, which stands under the list itself.
    sorted: Vec<u8>,
    /// What the page says of the sorted list, outside the lists. Any answer ends "sorting".
    words: &'static str,
    /// The reading whose sorted list the page waits for.
    sorting: Option<usize>,
    opening: Opening,
}

struct List;

/// Asks for the sorted list of the last reading.
fn sort(shown: &mut Shown) -> Effect {
    let of = shown.rows.len();
    shown.sorting = Some(of);
    shown.words = "sorting";
    Effect::Ask(Slot::Sorted(of))
}

impl Program for List {
    type Model = Shown;
    type Msg = Msg;
    type Effect = Effect;
    type Flags = Opening;
    type Slot = Slot;
    type Sub = u8;

    fn init(opening: Opening) -> (Shown, Vec<Effect>) {
        let mut shown = Shown {
            opening,
            ..Shown::default()
        };
        let effects = match opening {
            Opening::Nothing => Vec::new(),
            Opening::Sorted => vec![sort(&mut shown)],
            Opening::Clock => vec![Effect::Wait],
        };
        (shown, effects)
    }

    fn update(shown: &mut Shown, msg: Msg) -> Vec<Effect> {
        match msg {
            Msg::Sort => vec![sort(shown)],
            Msg::Soon => vec![Effect::Wait],
            Msg::Read(Slot::Tick, _) => match shown.opening {
                Opening::Clock => vec![sort(shown), Effect::Wait],
                Opening::Nothing | Opening::Sorted => vec![sort(shown)],
            },
            Msg::Read(Slot::Rows, Some(rows)) => {
                shown.rows = rows;
                match shown.sorting {
                    Some(_) => vec![sort(shown)],
                    None => Vec::new(),
                }
            }
            Msg::Read(Slot::Sorted(of), Some(rows)) if shown.sorting == Some(of) => {
                shown.sorted = rows;
                shown.sorting = None;
                shown.words = "";
                match shown.opening {
                    Opening::Sorted => vec![Effect::Ask(Slot::More)],
                    Opening::Nothing | Opening::Clock => Vec::new(),
                }
            }
            Msg::Read(Slot::More, Some(rows)) => {
                shown.sorted.extend(rows);
                Vec::new()
            }
            Msg::Read(Slot::Sorted(of), None) if shown.sorting == Some(of) => {
                shown.sorting = None;
                shown.words = "not sorted";
                Vec::new()
            }
            Msg::Read(Slot::Sorted(_), _) => {
                shown.words = "";
                Vec::new()
            }
            Msg::Read(Slot::Rows | Slot::More, None) => Vec::new(),
        }
    }

    fn view(shown: &Shown) -> Node<Msg> {
        // A row stands above the others and one below, so that whatever comes moves a row in view.
        let row = |key: String| (key.clone(), el(Tag::Li).child(text(key)).node());
        let [top, end] = ["top", "end"].map(|key| row(key.to_owned()));
        el(Tag::Div)
            .child(
                el(Tag::Ul)
                    .rows(
                        [top]
                            .into_iter()
                            .chain(shown.rows.iter().map(|r| row(format!("r{r}"))))
                            .chain(shown.sorted.iter().map(|r| row(format!("s{r}"))))
                            .chain([end]),
                    )
                    .node(),
            )
            .child(el(Tag::P).child(text(shown.words)).node())
            .child(
                el(Tag::Button)
                    .set(Attr::Class, "sort")
                    .click(Msg::Sort)
                    .child(text("Sort"))
                    .node(),
            )
            .child(
                el(Tag::Button)
                    .set(Attr::Class, "soon")
                    .click(Msg::Soon)
                    .child(text("Sort soon"))
                    .node(),
            )
            .node()
    }

    fn holds(msg: &Msg) -> Option<Source<Slot>> {
        match msg {
            Msg::Read(slot, _) => Some(Source::Slot(*slot)),
            Msg::Sort | Msg::Soon => None,
        }
    }

    fn subscriptions(_: &Shown) -> Subs<Slot, u8> {
        Subs::new().with(Slot::Rows, 0)
    }
}

impl Hosted for List {
    type Told = Told;
    fn told(effect: Effect, mut ask: impl FnMut(Slot) -> Handle) -> Told {
        match effect {
            Effect::Ask(slot) => Told::Ask { ask: ask(slot) },
            Effect::Wait => Told::Wait {
                ask: ask(Slot::Tick),
            },
        }
    }
    type Input = Wired;
    fn input(input: Wired, ask: impl FnOnce(Handle) -> Option<Slot>) -> Option<Msg> {
        match input {
            Wired::Loading { ask: handle } => ask(handle).map(|slot| Msg::Read(slot, None)),
            Wired::Rows {
                ask: handle, rows, ..
            }
            | Wired::Own { ask: handle, rows }
            | Wired::Answered { ask: handle, rows } => {
                ask(handle).map(|slot| Msg::Read(slot, Some(rows)))
            }
        }
    }
    type Reply = Wired;
    fn reply(reply: Wired, _: Vec<u8>, ask: impl FnOnce(Handle) -> Option<Slot>) -> Option<Msg> {
        Self::input(reply, ask)
    }
}

fn input(host: &mut Host<List>, input: &Value) {
    host.input(&input.to_string())
        .expect("an input")
        .expect("a live ask");
}

fn answer(host: &mut Host<List>, ask: u64, rows: &[u8], held: &[&str], refused: &[&str]) {
    let at = json!({"read": {"life": held}, "waiting": [], "refused": refused});
    input(
        host,
        &json!({"type": "Rows", "ask": ask, "rows": rows, "at": at, "whose": "Outside"}),
    );
}

/// A reading from the listener, whose handle is the first.
fn read(host: &mut Host<List>, rows: &[u8], held: &[&str], refused: &[&str]) {
    answer(host, 0, rows, held, refused);
}

/// The answer to a one-time ask.
fn answered(host: &mut Host<List>, ask: u64, rows: &[u8]) {
    input(host, &json!({"type": "Answered", "ask": ask, "rows": rows}));
}

/// The asks the page has made since the last call, in order.
fn asked(host: &mut Host<List>) -> Vec<u64> {
    let told: Vec<Value> =
        serde_json::from_str(&host.effects().expect("effects")).expect("a list of them");
    told.iter()
        .map(|effect| effect["ask"].as_u64().expect("a handle"))
        .collect()
}

/// A press on the first of `ids` that takes one.
fn press(host: &mut Host<List>, ids: impl IntoIterator<Item = u32>) {
    ids.into_iter()
        .find_map(|id| host.event(id, 0, String::new(), None))
        .expect("a button takes the press");
}

fn nothing_new() -> String {
    json!({"type": "None"}).to_string()
}

fn opened(opening: &str) -> Host<List> {
    let (host, _) = Host::<List>::start(&json!(opening).to_string()).expect("it starts");
    host
}

/// A host whose list is loaded and in view.
fn loaded() -> Host<List> {
    loaded_from("Nothing")
}

fn loaded_from(opening: &str) -> Host<List> {
    let mut host = opened(opening);
    input(&mut host, &json!({"type": "Loading", "ask": 0}));
    read(&mut host, &[1, 9], &[], &[]);
    assert_eq!(host.show(), None);
    host.look(None, &(0..20).collect::<Vec<_>>());
    host
}

#[test]
fn a_source_that_has_read_nothing_has_not_loaded() {
    let mut host = opened("Nothing");
    host.look(None, &(0..20).collect::<Vec<_>>());
    input(&mut host, &json!({"type": "Loading", "ask": 0}));
    read(&mut host, &[1, 9], &[], &[]);
    assert_eq!(host.show(), None);
}

#[test]
fn a_reading_of_their_write_is_let_in_whenever_the_write_is_named() {
    for (held, refused) in [(&["w"][..], &[][..]), (&[][..], &["w"][..])] {
        let mut host = loaded();
        read(&mut host, &[1, 2, 9], held, refused);
        assert_ne!(host.news(), Ok(nothing_new()));
        host.wrote("w".to_owned());
        assert_eq!(host.show(), None);

        let mut host = loaded();
        host.wrote("w".to_owned());
        read(&mut host, &[1, 2, 9], held, refused);
        assert_eq!(host.show(), None);
    }
}

/// Both models take it, as they take an answer to the person.
#[test]
fn what_only_the_person_wrote_never_waits() {
    let mut host = loaded();
    read(&mut host, &[1, 2, 9], &[], &[]);
    assert_ne!(host.news(), Ok(nothing_new()));
    input(
        &mut host,
        &json!({"type": "Own", "ask": 0, "rows": [1, 2, 3, 9]}),
    );
    assert_eq!(host.show(), None);
}

#[test]
fn an_ask_of_the_persons_made_again_is_the_persons() {
    for answered in [0, 1] {
        let mut host = loaded();
        press(&mut host, 0..20);
        read(&mut host, &[1, 9], &[], &[]);
        let ask = asked(&mut host)[answered];
        answer(&mut host, ask, &[1, 2, 9], &[], &[]);
        assert_eq!(host.show(), None, "the answer to ask {answered}");
    }
}

#[test]
fn what_the_person_did_elsewhere_never_waits_and_another_s_row_it_brings_is_still_news() {
    let own = |host: &mut Host<List>, rows: &[u8]| {
        let at = json!({"read": {"life": []}, "waiting": [], "refused": []});
        input(
            host,
            &json!({"type": "Rows", "ask": 0, "rows": rows, "at": at, "whose": "Person"}),
        );
    };
    let mut host = loaded();
    own(&mut host, &[1, 2, 9]);
    assert_eq!(host.news(), Ok(nothing_new()));

    let mut host = loaded();
    read(&mut host, &[1, 2, 9], &[], &[]);
    own(&mut host, &[1, 2, 3, 9]);
    let news: Value = serde_json::from_str(&host.news().expect("news")).expect("JSON");
    assert_eq!(news, json!({"type": "New", "rows": 1}));
}

#[test]
fn the_answer_to_an_ask_of_the_opening_is_not_news_nor_is_the_answer_it_leads_to() {
    let mut host = loaded_from("Sorted");
    for rows in [&[1, 2, 9][..], &[3]] {
        let ask = asked(&mut host).pop().expect("an ask");
        answered(&mut host, ask, rows);
        assert_eq!(host.news(), Ok(nothing_new()));
    }
}

/// The two pages do the same at a tick; only who began the clock differs.
#[test]
fn what_a_clock_asks_is_the_persons_only_if_their_step_began_the_clock() {
    let mut pressed = loaded();
    press(&mut pressed, (0..20).rev());
    for (mut host, theirs) in [(pressed, true), (loaded_from("Clock"), false)] {
        let tick = asked(&mut host)[0];
        answered(&mut host, tick, &[]);
        let ask = asked(&mut host)[0];
        answered(&mut host, ask, &[1, 2, 9]);
        assert_eq!(host.news() == Ok(nothing_new()), theirs);
    }
}

#[derive(Debug)]
enum Step {
    Read(&'static [u8]),
    /// A press on "Sort".
    Sort,
    /// A press on "Sort soon", and its moment passes.
    Soon,
}

/// Whether the page shows `words`.
fn shows(host: &Host<List>, words: &str) -> bool {
    let page = host.fresh();
    page.windows(words.len())
        .any(|part| part == words.as_bytes())
}

/// The older model drops a sorted list that names a reading which waits, so the page shows the model now. One that it
/// takes lets in nothing else, and neither does a refusal, which stands outside the lists.
#[test]
fn the_answer_to_the_person_is_shown_with_what_it_was_made_from() {
    let (longer, as_long) = (&[1, 2, 9], &[2, 9]);
    // What comes, in order, and whether the older model waits for the last ask for the sorted list too.
    let cases: [(&[Step], bool); 8] = [
        (&[Step::Read(longer), Step::Sort], false),
        (&[Step::Read(as_long), Step::Sort], true),
        // The ask was made before the page fell behind, and is made again.
        (&[Step::Sort, Step::Read(as_long)], true),
        // It is made again, by another name.
        (&[Step::Sort, Step::Read(longer)], false),
        // Only the older model asked by this name at the press; the model now does at the next reading.
        (&[Step::Read(longer), Step::Sort, Step::Read(as_long)], true),
        // A second press, while the first waits for its answer.
        (&[Step::Read(longer), Step::Sort, Step::Soon], false),
        (&[Step::Read(as_long), Step::Sort, Step::Soon], true),
        (
            &[
                Step::Read(as_long),
                Step::Sort,
                Step::Read(longer),
                Step::Soon,
            ],
            false,
        ),
    ];
    for (steps, taken) in cases {
        for refused in [false, true] {
            let mut host = loaded();
            for step in steps {
                match step {
                    Step::Read(rows) => read(&mut host, rows, &[], &[]),
                    Step::Sort => press(&mut host, 0..20),
                    Step::Soon => {
                        press(&mut host, (0..20).rev());
                        let tick = asked(&mut host).pop().expect("a clock");
                        answered(&mut host, tick, &[]);
                    }
                }
            }
            assert_ne!(host.news(), Ok(nothing_new()), "it waits: {steps:?}");
            let ask = asked(&mut host).pop().expect("an ask");
            let words = if refused {
                input(&mut host, &json!({"type": "Loading", "ask": ask}));
                "not sorted"
            } else {
                answered(&mut host, ask, &[4, 5]);
                "s4"
            };
            assert!(shows(&host, words), "{steps:?}, refused: {refused}");
            let waits = host.show().is_some();
            assert_eq!(waits, taken || refused, "{steps:?}, refused: {refused}");
        }
    }
}

/// Neither model waits for it: the first ask has a newer one after it, or its answer came by the same name already.
#[test]
fn an_answer_that_changes_nothing_lets_in_nothing() {
    for (first, second, late) in [
        (&[1, 2, 9][..], &[1, 2, 3, 9][..], 0),
        (&[1, 9], &[2, 9], 1),
    ] {
        let mut host = loaded();
        read(&mut host, first, &[], &[]);
        press(&mut host, 0..20);
        read(&mut host, second, &[], &[]);
        let asks = asked(&mut host);
        if late == 1 {
            answered(&mut host, asks[0], &[4]);
            assert!(shows(&host, "s4"));
        }
        let news = host.news();
        assert_ne!(news, Ok(nothing_new()));
        answered(&mut host, asks[late], &[5]);
        assert_eq!(host.news(), news);
        assert!(!shows(&host, "s5"));
    }
}

/// Two asks are out, and only the older model takes the answer to the first. The answer to the second is dropped by it.
#[test]
fn the_newest_answer_is_shown_over_an_older_one() {
    for newest in [&[4][..], &[5, 4]] {
        let mut host = loaded();
        press(&mut host, 0..20);
        read(&mut host, &[1, 2, 9], &[], &[]);
        let asks = asked(&mut host);
        answered(&mut host, asks[0], &[4, 5]);
        assert!(shows(&host, "s5") && host.show().is_some());
        answered(&mut host, asks[1], newest);
        assert_eq!(host.show(), None, "{newest:?}");
    }
}

/// The answer only takes a row from the longer sorted list that waits, and the page shows neither.
#[test]
fn an_answer_narrower_than_what_waits_is_shown() {
    let mut host = loaded_from("Clock");
    let tick = asked(&mut host)[0];
    answered(&mut host, tick, &[]);
    let ask = asked(&mut host)[0];
    answered(&mut host, ask, &[4, 5]);
    read(&mut host, &[1, 2, 9], &[], &[]);
    press(&mut host, 0..20);
    let ask = asked(&mut host).pop().expect("an ask");
    assert!(!shows(&host, "s4"));
    answered(&mut host, ask, &[4]);
    assert!(shows(&host, "s4"));
    assert_eq!(host.show(), None);
}

/// The older model drops an answer that brings no row and only puts them in another order.
#[test]
fn an_answer_that_only_reorders_is_shown() {
    let mut host = loaded();
    press(&mut host, 0..20);
    let ask = asked(&mut host).pop().expect("an ask");
    answered(&mut host, ask, &[4, 5]);
    read(&mut host, &[1, 2, 9], &[], &[]);
    press(&mut host, 0..20);
    let ask = asked(&mut host).pop().expect("an ask");
    answered(&mut host, ask, &[5, 4]);
    assert_eq!(host.show(), None);
}

/// The row that waited is told as new, and the row that only the answer brings is not.
#[test]
fn what_an_answer_lets_in_is_told_as_new() {
    let mut host = loaded();
    read(&mut host, &[1, 2, 9], &[], &[]);
    press(&mut host, 0..20);
    let ask = asked(&mut host).pop().expect("an ask");
    answered(&mut host, ask, &[1, 2, 9, 7]);
    let news: Value = serde_json::from_str(&host.news().expect("news")).expect("json");
    assert_eq!(news, json!({"type": "New", "rows": 1}));
    assert_eq!(host.show(), None);
}
