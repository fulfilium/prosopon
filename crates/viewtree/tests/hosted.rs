//! The page runtime behind a host, over JSON: the boundary a web page drives.
//!
//! 1. A press that writes a shared part starts the store's source with the write to send, and marks nothing busy.
//! 2. The store's answer, as a reply on the source's handle, takes the write and the tally, and the source then neither
//!    sends nor asks.
//! 3. An unreached store turns the send into a wait for the network, and the network's return sends again.
//! 4. A store input that names a handle the host does not hold steps nothing.

mod toy;

use std::convert::Infallible;

use prodrome_json::FromJson;
use serde::Serialize;
use serde_json::{Value, json};
use viewtree::dom::{Dom, Shape};
use viewtree::host::Host;
use viewtree::node::el;
use viewtree::page::{HostedPage, Page, Paged, Writes};
use viewtree::patch::{self, ROOT};
use viewtree::replica::Computes;
use viewtree::state::{Known, Update};
use viewtree::{Attr, Clock, Frontier, Handle, Node, On, Parts, ReadAt, Tag};

use toy::{Held, Marks, TALLY, Tally};

#[derive(Parts)]
#[store(Held)]
#[expect(
    dead_code,
    reason = "a struct of parts names them; it is never a value"
)]
struct Sheet {
    #[place(shared = "test")]
    marks: Marks,
    #[place(shared = "test")]
    tally: Tally,
}

/// The page's one act.
#[derive(Clone)]
enum Act {
    MarkSeven,
}

/// The page's own input, which it never gets.
#[derive(FromJson)]
struct Ping {
    #[expect(dead_code, reason = "read only to tell it from the store's inputs")]
    ping: u8,
}

impl Frontier for Ping {
    fn at(&self) -> ReadAt {
        ReadAt::Unsaid
    }
}

/// The page's effect as its host reads it: it has none to tell.
#[derive(Serialize)]
struct Nothing;

impl Clock for Nothing {
    fn clock(&self) -> Option<Handle> {
        None
    }
}

impl Page for Sheet {
    type State = Sheet;
    type Act = Act;
    type Effect = ();
    type Flags = ();

    fn init((): ()) -> (Vec<Act>, Vec<()>) {
        (Vec::new(), Vec::new())
    }

    fn act(_: &Known<Sheet>, Act::MarkSeven: Act) -> (Update<Sheet>, Vec<()>) {
        let update = Update::undoable::<SheetMarks>("Marked.", [(7, 7)]);
        (update, Vec::new())
    }

    fn view(known: &Known<Sheet>) -> Node<Act> {
        el(Tag::Button)
            .set(Attr::Class, "mark")
            .click(Act::MarkSeven)
            .child(format!("{:?} {}", known.marks.value, known.tally.value))
            .node()
    }
}

impl Writes for Sheet {
    fn replica((): &()) -> SheetReplica {
        SheetReplica {
            store: Held::default(),
            marks: Computes::tab(),
            tally: Computes::server(TALLY),
        }
    }

    fn now(_: &Known<Sheet>) -> u64 {
        0
    }
}

impl HostedPage for Sheet {
    type Told = Nothing;
    fn told((): (), _: impl FnMut(Infallible) -> Handle) -> Nothing {
        Nothing
    }
    type Input = Ping;
    fn input(_: Ping, _: impl FnOnce(Handle) -> Option<Infallible>) -> Option<Act> {
        None
    }
    type Reply = Ping;
    fn reply(_: Ping, _: Vec<u8>, _: impl FnOnce(Handle) -> Option<Infallible>) -> Option<Act> {
        None
    }
}

fn subs(host: &mut Host<Paged<Sheet>>) -> Value {
    serde_json::from_str(&host.subs().expect("subs write")).expect("subs read")
}

fn busy(dom: &Dom) -> bool {
    let mut all = Vec::new();
    dom.ids(ROOT, &mut all);
    all.iter().any(|id| match &dom.nodes[id] {
        Shape::Element { attrs, .. } => attrs.contains_key("aria-busy"),
        Shape::Text(_) | Shape::Foreign { .. } | Shape::Block { .. } => false,
    })
}

fn button(dom: &Dom) -> u32 {
    let mut all = Vec::new();
    dom.ids(ROOT, &mut all);
    all.into_iter()
        .find(|id| matches!(&dom.nodes[id], Shape::Element { tag: "button", .. }))
        .expect("the button")
}

#[test]
fn the_store_is_one_source_a_write_starts_and_an_answer_or_the_reach_moves() {
    let (mut host, first) = Host::<Paged<Sheet>>::start("null").expect("flags");
    let mut dom = Dom::default();
    dom.apply(&patch::decode(&first).expect("patches read back"));
    assert_eq!(
        subs(&mut host)[0]["source"],
        json!({"type": "Send", "letter": [], "readings": ["tally"]}),
        "nothing to send is a read, and the tally is asked for"
    );
    let button = button(&dom);

    let pressed = host
        .event(button, On::Click.code(), String::new(), None)
        .expect("a press is taken");
    dom.apply(&patch::decode(&pressed).expect("patches read back"));
    assert!(!busy(&dom), "the store's source marks no press busy");
    let started = subs(&mut host);
    assert_eq!(
        started[0]["source"],
        json!({"type": "Send", "letter": [{"key": "w0000", "row": 7}], "readings": ["tally"]})
    );
    let store = started[0]["slot"].clone();
    assert_eq!(
        host.asked(serde_json::from_value(store.clone()).expect("a handle")),
        Some("Store")
    );

    let unreached = json!({"type": "Unreached", "ask": store}).to_string();
    assert!(host.input(&unreached).expect("reads").is_some());
    assert_eq!(subs(&mut host)[0]["source"], json!({"type": "Wait"}));
    let online = json!({"type": "Online", "ask": store}).to_string();
    assert!(host.input(&online).expect("reads").is_some());
    let resent = subs(&mut host);
    assert_eq!(
        resent[0]["source"],
        json!({"type": "Send", "letter": [{"key": "w0000", "row": 7}], "readings": ["tally"]})
    );
    let store = resent[0]["slot"].clone();

    let garbled = json!({"type": "Stored", "ask": store, "at": 0, "whose": "Outside"}).to_string();
    assert!(
        host.reply(&garbled, b"not json".to_vec())
            .expect("reads")
            .is_some()
    );
    assert_eq!(
        subs(&mut host)[0]["source"],
        json!({"type": "Wait"}),
        "an answer that does not read is no answer"
    );
    let online = json!({"type": "Online", "ask": store}).to_string();
    assert!(host.input(&online).expect("reads").is_some());
    let store = subs(&mut host)[0]["slot"].clone();

    let stored = json!({"type": "Stored", "ask": store, "at": 0, "whose": "Outside"}).to_string();
    let answer = json!({
        "log": [{"key": "w0000", "row": 7}],
        "refused": {},
        "values": {"tally": 1}
    })
    .to_string()
    .into_bytes();
    assert!(host.reply(&stored, answer).expect("reads").is_some());
    assert_eq!(
        subs(&mut host)[0]["source"],
        json!({"type": "Send", "letter": [], "readings": []}),
        "what is taken and answered, the source neither sends nor asks"
    );
}

/// A press on Undo names its notice's slot, so a press on a notice that has gone writes nothing, and nor does one that
/// names the store.
#[test]
fn a_press_on_undo_is_heard_once_through_the_slot_of_its_notice() {
    let (mut host, first) = Host::<Paged<Sheet>>::start("null").expect("flags");
    let mut dom = Dom::default();
    dom.apply(&patch::decode(&first).expect("patches read back"));
    let store = subs(&mut host)[0]["slot"].clone();
    host.event(button(&dom), On::Click.code(), String::new(), None)
        .expect("a press is taken");
    let started = subs(&mut host);
    let notice = started
        .as_array()
        .expect("a list")
        .iter()
        .find(|patch| patch["source"]["type"] == "Undo")
        .expect("the notice starts");
    assert_eq!(
        notice["source"],
        json!({"type": "Undo", "words": "Marked."})
    );

    let press = |slot: &Value| json!({"type": "Undo", "ask": slot}).to_string();
    assert!(host.input(&press(&store)).expect("reads").is_none());
    assert!(
        host.input(&press(&notice["slot"]))
            .expect("reads")
            .is_some()
    );
    let undone = subs(&mut host).to_string();
    assert!(undone.contains("w0001"), "the inverse is sent: {undone}");
    assert!(undone.contains("Stop"), "the notice stops: {undone}");
    assert!(
        host.input(&press(&notice["slot"]))
            .expect("reads")
            .is_none()
    );
}
