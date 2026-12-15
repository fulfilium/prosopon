//! The law "a pressed control is busy until its asks are answered", over a program whose button
//! `n` asks `n % 3` times when pressed, so some presses ask nothing, one ask or several, and a host
//! kept as data that answers, or lets go, any ask in any order:
//!
//! 1. After a press, the pressed button carries `aria-busy` exactly while an ask its press made is
//!    unanswered and not let go, and no other button does.
//! 2. A busy button takes no press.
//! 3. A press that asks nothing never marks.

use std::collections::{BTreeMap, BTreeSet};

use prodrome_json::FromJson;
use proptest::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::json;
use viewtree::dom::{Dom, Shape};
use viewtree::host::{Host, Hosted};
use viewtree::node::el;
use viewtree::patch::{self, ROOT};
use viewtree::{Attr, Handle, Kinded, Node, On, Program, Tag};

const BUTTONS: u8 = 6;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Wait(u8);

impl Kinded for Wait {
    fn kind(&self) -> &'static str {
        "Wait"
    }
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Told(Handle);

#[derive(Debug, Clone, FromJson)]
struct Answer {
    ask: Handle,
}

#[derive(Clone)]
enum Msg {
    Press(u8),
    Got,
}

struct Asking;

impl Program for Asking {
    type Model = u32;
    type Msg = Msg;
    type Effect = Wait;
    type Flags = ();
    type Slot = Wait;
    type Sub = u8;

    fn init((): ()) -> (u32, Vec<Wait>) {
        (0, Vec::new())
    }

    fn update(answered: &mut u32, msg: Msg) -> Vec<Wait> {
        match msg {
            Msg::Press(n) => (0..n % 3).map(|_| Wait(n)).collect(),
            Msg::Got => {
                *answered += 1;
                Vec::new()
            }
        }
    }

    fn view(answered: &u32) -> Node<Msg> {
        let buttons = (0..BUTTONS).map(|n| {
            el(Tag::Button)
                .set(Attr::Class, format!("b{n}"))
                .click(Msg::Press(n))
                .child(answered.to_string())
                .node()
        });
        buttons.fold(el(Tag::Div), viewtree::node::El::child).node()
    }
}

impl Hosted for Asking {
    type Told = Vec<Told>;
    fn told(effect: Wait, mut ask: impl FnMut(Wait) -> Handle) -> Vec<Told> {
        vec![Told(ask(effect))]
    }
    type Input = Answer;
    fn input(input: Answer, ask: impl FnOnce(Handle) -> Option<Wait>) -> Option<Msg> {
        ask(input.ask).map(|_| Msg::Got)
    }
    type Reply = Answer;
    fn reply(reply: Answer, _: Vec<u8>, ask: impl FnOnce(Handle) -> Option<Wait>) -> Option<Msg> {
        Self::input(reply, ask)
    }
}

#[derive(Debug, Clone)]
enum Op {
    Press(u8),
    Answer(usize),
    LetGo(usize),
}

fn op() -> impl Strategy<Value = Op> {
    prop_oneof![
        (0..BUTTONS).prop_map(Op::Press),
        any::<usize>().prop_map(Op::Answer),
        any::<usize>().prop_map(Op::LetGo),
    ]
}

struct Page {
    host: Host<Asking>,
    dom: Dom,
    /// The painted node of each button.
    buttons: BTreeMap<u8, u32>,
    /// What each button's press asked and has not seen answered or let go.
    waiting: BTreeMap<u8, BTreeSet<Handle>>,
    seen: Vec<Handle>,
}

impl Page {
    fn open() -> Self {
        let (host, first) = Host::<Asking>::start("null").expect("flags");
        let mut page = Self {
            host,
            dom: Dom::default(),
            buttons: BTreeMap::new(),
            waiting: BTreeMap::new(),
            seen: Vec::new(),
        };
        page.paint(&first);
        let mut all = Vec::new();
        page.dom.ids(ROOT, &mut all);
        for id in all {
            if let Shape::Element { attrs, .. } = &page.dom.nodes[&id]
                && let Some(n) = attrs.get("class").and_then(|c| c.strip_prefix('b'))
            {
                page.buttons.insert(n.parse().expect("a button number"), id);
            }
        }
        page
    }

    fn paint(&mut self, bytes: &[u8]) {
        self.dom
            .apply(&patch::decode(bytes).expect("patches read back"));
    }

    fn busy(&self, n: u8) -> bool {
        match &self.dom.nodes[&self.buttons[&n]] {
            Shape::Element { attrs, .. } => attrs.get("aria-busy").is_some_and(|v| v == "true"),
            Shape::Text(_) | Shape::Foreign { .. } | Shape::Block { .. } => false,
        }
    }

    fn press(&mut self, n: u8) {
        let pressed = self
            .host
            .event(self.buttons[&n], On::Click.code(), String::new());
        if self.waiting.contains_key(&n) {
            assert!(pressed.is_none(), "a busy button takes no press");
            return;
        }
        let bytes = pressed.expect("a button that is not busy takes a press");
        self.paint(&bytes);
        let told: Vec<Vec<Told>> =
            serde_json::from_str(&self.host.effects().expect("effects print")).expect("an array");
        let asked: BTreeSet<Handle> = told.into_iter().flatten().map(|Told(h)| h).collect();
        self.seen.extend(&asked);
        if !asked.is_empty() {
            self.waiting.insert(n, asked);
        }
    }

    fn pick(&self, at: usize) -> Option<Handle> {
        (!self.seen.is_empty()).then(|| self.seen[at % self.seen.len()])
    }

    fn settle(&mut self, handle: Handle) {
        for waiting in self.waiting.values_mut() {
            waiting.remove(&handle);
        }
        self.waiting.retain(|_, waiting| !waiting.is_empty());
    }

    fn answer(&mut self, at: usize) {
        let Some(handle) = self.pick(at) else { return };
        let patches = self
            .host
            .input(&json!({ "ask": handle }).to_string())
            .expect("an input it reads");
        if let Some(bytes) = patches {
            self.paint(&bytes);
        }
        self.settle(handle);
        self.host.effects().expect("effects print");
    }

    fn let_go(&mut self, at: usize) {
        let Some(handle) = self.pick(at) else { return };
        let bytes = self.host.let_go(handle);
        self.paint(&bytes);
        self.settle(handle);
    }

    fn marks_the_waiting(&self) {
        for n in 0..BUTTONS {
            assert_eq!(
                self.busy(n),
                self.waiting.contains_key(&n),
                "button {n} is busy exactly while its asks wait"
            );
        }
    }
}

proptest! {
    #[test]
    fn a_pressed_control_is_busy_until_its_asks_are_answered(
        ops in proptest::collection::vec(op(), 0..60),
    ) {
        let mut page = Page::open();
        for op in &ops {
            match op {
                Op::Press(n) => page.press(*n),
                Op::Answer(at) => page.answer(*at),
                Op::LetGo(at) => page.let_go(*at),
            }
            page.marks_the_waiting();
        }
    }
}
