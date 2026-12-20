//! The page runtime behind a host, over JSON: the boundary a web page drives.
//!
//! 1. A press that writes a shared part starts the store's source with the write to send, and marks nothing busy.
//! 2. The store's answer, as a reply on the source's handle, takes the write and stops the source.
//! 3. An unreached store turns the send into a wait for the network, and the network's return sends again.
//! 4. A store input that names a handle the host does not hold steps nothing.

use std::collections::BTreeSet;

use prodrome_json::FromJson;
use serde_json::{Value, json};
use viewtree::dom::{Dom, Shape};
use viewtree::host::Host;
use viewtree::node::el;
use viewtree::page::{HostedPage, Page, Paged, Reading, Replica};
use viewtree::patch::{self, ROOT};
use viewtree::state::{Known, ObjectKey, Part, Update, Writers};
use viewtree::{At, Attr, Frontier, Handle, Kinded, Node, On, Parts, Tag};

struct Marks;

impl Part for Marks {
    type Value = BTreeSet<String>;
    type Event = String;
    type Key = String;
    const WRITERS: Writers = Writers::Commute;
    fn apply(value: &mut BTreeSet<String>, word: &String) {
        value.insert(word.clone());
    }
    fn key(word: &String) -> String {
        word.clone()
    }
}

#[derive(Parts)]
#[expect(
    dead_code,
    reason = "a struct of parts names them; it is never a value"
)]
struct Sheet {
    #[place(shared = "test")]
    marks: Marks,
}

/// The store took these writes.
#[derive(Debug, Clone, FromJson)]
struct Took {
    taken: Vec<String>,
}

#[derive(Debug, Clone, Default)]
struct Kept {
    own: Vec<String>,
    taken: BTreeSet<ObjectKey>,
}

impl Replica for Kept {
    type Part = Marks;
    type Object = String;
    type Answer = Took;

    fn seal(&mut self, word: &String, _: u64) -> Result<(), String> {
        self.own.push(word.clone());
        Ok(())
    }

    fn read(&self) -> Result<Reading<Marks>, String> {
        Ok(Reading {
            value: self.own.iter().cloned().collect(),
            own: self
                .own
                .iter()
                .map(|word| (ObjectKey(word.clone()), (word.clone(), 0)))
                .collect(),
            settled: self.taken.clone(),
            refused: std::collections::BTreeMap::new(),
        })
    }

    fn object(&self, key: &ObjectKey) -> Result<String, String> {
        Ok(key.0.clone())
    }

    fn join(&mut self, answer: Took) -> Result<(), String> {
        self.taken.extend(answer.taken.into_iter().map(ObjectKey));
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Unasked {}

impl Kinded for Unasked {
    fn kind(&self) -> &'static str {
        match *self {}
    }
}

/// The page's own input, which it never gets.
#[derive(FromJson)]
struct Ping {
    #[expect(dead_code, reason = "read only to tell it from the store's inputs")]
    ping: u8,
}

impl Frontier for Ping {
    fn at(&self) -> Option<&At> {
        None
    }
}

impl Page for Sheet {
    type State = Sheet;
    type Act = String;
    type Effect = ();
    type Flags = ();
    type Replica = Kept;
    type Slot = Unasked;
    type Sub = ();

    fn init((): ()) -> (Kept, Vec<()>) {
        (Kept::default(), Vec::new())
    }

    fn act(_: &Known<Sheet>, word: String) -> (Update<Sheet>, Vec<()>) {
        (Sheet::marks(word), Vec::new())
    }

    fn view(known: &Known<Sheet>) -> Node<String> {
        let marks = known
            .marks
            .value
            .iter()
            .cloned()
            .collect::<Vec<_>>()
            .join(",");
        el(Tag::Button)
            .set(Attr::Class, "mark")
            .click(format!("m{}", known.marks.value.len()))
            .child(marks)
            .node()
    }

    fn now(_: &Known<Sheet>) -> u64 {
        0
    }
}

impl HostedPage for Sheet {
    type Told = ();
    fn told((): (), _: impl FnMut(Unasked) -> Handle) {}
    type Input = Ping;
    fn input(_: Ping, _: impl FnOnce(Handle) -> Option<Unasked>) -> Option<String> {
        None
    }
    type Reply = Ping;
    fn reply(_: Ping, _: Vec<u8>, _: impl FnOnce(Handle) -> Option<Unasked>) -> Option<String> {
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

#[test]
fn the_store_is_one_source_a_write_starts_and_an_answer_or_the_reach_moves() {
    let (mut host, first) = Host::<Paged<Sheet>>::start("null").expect("flags");
    let mut dom = Dom::default();
    dom.apply(&patch::decode(&first).expect("patches read back"));
    assert_eq!(subs(&mut host), json!([]), "nothing to send, no source");
    let mut all = Vec::new();
    dom.ids(ROOT, &mut all);
    let button = all
        .into_iter()
        .find(|id| matches!(&dom.nodes[id], Shape::Element { tag: "button", .. }))
        .expect("the button");

    let pressed = host
        .event(button, On::Click.code(), String::new(), None)
        .expect("a press is taken");
    dom.apply(&patch::decode(&pressed).expect("patches read back"));
    assert!(!busy(&dom), "the store's source marks no press busy");
    let started = subs(&mut host);
    assert_eq!(
        started[0]["source"],
        json!({"type": "Send", "objects": ["m0"]})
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
        json!({"type": "Send", "objects": ["m0"]})
    );
    let store = resent[0]["slot"].clone();

    let garbled = json!({"type": "Stored", "ask": store}).to_string();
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

    let stored = json!({"type": "Stored", "ask": store}).to_string();
    let answer = json!({"taken": ["m0"]}).to_string().into_bytes();
    assert!(host.reply(&stored, answer).expect("reads").is_some());
    assert_eq!(subs(&mut host), json!([{"type": "Stop", "slot": store}]));

    let stale = json!({"type": "Online", "ask": store}).to_string();
    assert!(
        host.input(&stale).expect("reads").is_none(),
        "a stopped source steps nothing"
    );
}
