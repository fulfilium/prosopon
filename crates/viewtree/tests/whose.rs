//! Whose a reading is, at the host's door: a list whose one listener brings the whole of it, with
//! the state each was read at, and whose button asks for it sorted, again at each reading until
//! the sorted list comes. The runtime's laws (`still.rs`) hold what follows from a state; here the
//! host finds that state out.

use prodrome_json::FromJson;
use serde::Serialize;
use serde_json::{Value, json};
use viewtree::host::{Host, Hosted};
use viewtree::node::{el, text};
use viewtree::{At, Attr, Frontier, Handle, Node, Program, ReadAt, Source, Subs, Tag};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Slot {
    Rows,
    Sorted,
}

viewtree::kinded!(Slot: Rows, Sorted);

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
    },
    /// The rows of a source that only the person writes to.
    Own {
        ask: Handle,
        rows: Vec<u8>,
    },
}

impl Frontier for Wired {
    fn at(&self) -> ReadAt {
        match self {
            Wired::Loading { .. } => ReadAt::Unread,
            Wired::Rows { at, .. } => ReadAt::State(at.clone()),
            Wired::Own { .. } => ReadAt::Own,
        }
    }
}

#[derive(Serialize)]
struct Told {
    ask: Handle,
}

#[derive(Clone)]
enum Msg {
    Sort,
    Read(Slot, Option<Vec<u8>>),
}

/// The one effect: ask for the list sorted.
struct Sort;

#[derive(Clone, Default)]
struct Shown {
    rows: Vec<u8>,
    sorted: Option<Vec<u8>>,
    sorting: bool,
}

struct List;

impl Program for List {
    type Model = Shown;
    type Msg = Msg;
    type Effect = Sort;
    type Flags = ();
    type Slot = Slot;
    type Sub = u8;

    fn init((): ()) -> (Shown, Vec<Sort>) {
        (Shown::default(), Vec::new())
    }

    fn update(shown: &mut Shown, msg: Msg) -> Vec<Sort> {
        match msg {
            Msg::Sort => shown.sorting = true,
            Msg::Read(Slot::Rows, Some(rows)) => shown.rows = rows,
            Msg::Read(Slot::Sorted, Some(rows)) => {
                shown.sorted = Some(rows);
                shown.sorting = false;
                return Vec::new();
            }
            Msg::Read(_, None) => return Vec::new(),
        }
        if shown.sorting {
            vec![Sort]
        } else {
            Vec::new()
        }
    }

    fn view(shown: &Shown) -> Node<Msg> {
        let rows = shown.sorted.as_ref().unwrap_or(&shown.rows);
        // A row stands above the others and one below, so that whatever comes moves a row in view.
        let row = |key: String| (key.clone(), el(Tag::Li).child(text(key)).node());
        let [top, end] = ["top", "end"].map(|key| row(key.to_owned()));
        el(Tag::Div)
            .child(
                el(Tag::Ul)
                    .rows(
                        [top]
                            .into_iter()
                            .chain(rows.iter().map(|r| row(format!("r{r}"))))
                            .chain([end]),
                    )
                    .node(),
            )
            .child(
                el(Tag::Button)
                    .set(Attr::Class, "sort")
                    .click(Msg::Sort)
                    .child(text("Sort"))
                    .node(),
            )
            .node()
    }

    fn holds(msg: &Msg) -> Option<Source<Slot>> {
        match msg {
            Msg::Read(slot, _) => Some(Source::Slot(*slot)),
            Msg::Sort => None,
        }
    }

    fn subscriptions(_: &Shown) -> Subs<Slot, u8> {
        Subs::new().with(Slot::Rows, 0)
    }
}

impl Hosted for List {
    type Told = Told;
    fn told(Sort: Sort, mut ask: impl FnMut(Slot) -> Handle) -> Told {
        Told {
            ask: ask(Slot::Sorted),
        }
    }
    type Input = Wired;
    fn input(input: Wired, ask: impl FnOnce(Handle) -> Option<Slot>) -> Option<Msg> {
        match input {
            Wired::Loading { ask: handle } => ask(handle).map(|slot| Msg::Read(slot, None)),
            Wired::Rows {
                ask: handle, rows, ..
            }
            | Wired::Own { ask: handle, rows } => {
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
        &json!({"type": "Rows", "ask": ask, "rows": rows, "at": at}),
    );
}

/// A reading from the listener, whose handle is the first.
fn read(host: &mut Host<List>, rows: &[u8], held: &[&str], refused: &[&str]) {
    answer(host, 0, rows, held, refused);
}

fn nothing_new() -> String {
    json!({"type": "None"}).to_string()
}

/// A host whose list is loaded and in view.
fn loaded() -> Host<List> {
    let (mut host, _) = Host::<List>::start("null").expect("it starts");
    input(&mut host, &json!({"type": "Loading", "ask": 0}));
    read(&mut host, &[1, 9], &[], &[]);
    assert_eq!(host.show(), None);
    host.look(None, &(0..20).collect::<Vec<_>>());
    host
}

#[test]
fn a_source_that_has_read_nothing_has_not_loaded() {
    let (mut host, _) = Host::<List>::start("null").expect("it starts");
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
        host.effects().expect("effects");
        (0..20)
            .find_map(|id| host.event(id, 0, String::new(), None))
            .expect("the button takes the press");
        read(&mut host, &[1, 9], &[], &[]);
        let asks: Value = serde_json::from_str(&host.effects().expect("effects")).expect("JSON");
        let ask = asks[answered]["ask"].as_u64().expect("a handle");
        answer(&mut host, ask, &[1, 2, 9], &[], &[]);
        assert_eq!(host.show(), None, "the answer to ask {answered}");
    }
}
