//! The law "a pressed control is busy until what it waits for is answered", over a program whose
//! button `n` asks `n % 3` things of the network and `n / 3 % 3` keeps of the device when pressed,
//! so a press asks nothing, one ask or several, of either kind or both; a list of two rows under one
//! intent handler and one key handler; a field whose typing asks; and a host kept as data that
//! answers, or lets go, any ask in any order. A press waits for the keeps of its step, or for every
//! ask of a step that keeps nothing:
//!
//! 1. After a press, the pressed control carries `aria-busy` exactly while an ask it waits for
//!    is unanswered and not let go, and no other element does.
//! 2. A busy control takes no press, and a press on any other control is taken.
//! 3. A press that asks nothing never marks.
//! 4. A field's typing, and a key with no row under the cursor, ask and mark nothing.
//!
//! One more button waits by the view's word, as `data-waiting` with no handler: its own press makes it
//! wait, and every other ask of the list or the field turns that over, with no regard to the host's mark.
//!
//! 5. The page shows the host's mark and the view's word each as long as its owner says it, after any
//!    order of presses, answers and drawings, and a button that waits by the view takes no press.

use std::collections::{BTreeMap, BTreeSet};

use prodrome_json::FromJson;
use proptest::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::json;
use viewtree::dom::{Dom, Shape};
use viewtree::host::{Host, Hosted};
use viewtree::node::el;
use viewtree::patch::{self, ROOT};
use viewtree::{
    Answerable, Answerer, Attr, Frontier, Handle, Kinded, Node, On, Program, ReadAt, Tag,
};

const ROWS: [&str; 2] = ["a", "b"];

const BUTTONS: u8 = 9;

/// The button that waits by the view's word.
const WAITER: u8 = BUTTONS + 1;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Wait {
    Sent(u8),
    Kept(u8),
}

impl Kinded for Wait {
    fn kind(&self) -> &'static str {
        "Wait"
    }
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
enum Told {
    Sent(Handle),
    Kept(Handle),
}

impl Answerable for Told {
    fn answerer(&self) -> Option<Answerer> {
        match self {
            Told::Sent(_) => None,
            Told::Kept(ask) => Some(Answerer::Keeping(*ask)),
        }
    }
}

#[derive(Debug, Clone, FromJson)]
struct Answer {
    ask: Handle,
}

#[derive(Clone, Default)]
struct Model {
    answered: u32,
    /// Whether the view says that the waiting button waits.
    waits: bool,
}

#[derive(Clone)]
enum Msg {
    Press(u8),
    /// The waiting button's press, which asks once and makes the view say that it waits.
    Wait,
    /// An intent, a key or a field's words, each of which asks once and turns the view's word over.
    Ask,
    Got,
}

struct Asking;

impl Program for Asking {
    type Model = Model;
    type Msg = Msg;
    type Effect = Wait;
    type Flags = ();
    type Slot = Wait;
    type Sub = u8;

    fn init((): ()) -> (Model, Vec<Wait>) {
        (Model::default(), Vec::new())
    }

    fn update(model: &mut Model, msg: Msg) -> Vec<Wait> {
        match msg {
            Msg::Press(n) => (0..n % 3)
                .map(|_| Wait::Sent(n))
                .chain((0..n / 3 % 3).map(|_| Wait::Kept(n)))
                .collect(),
            Msg::Wait => {
                model.waits = true;
                vec![Wait::Sent(WAITER)]
            }
            Msg::Ask => {
                model.waits = !model.waits;
                vec![Wait::Sent(BUTTONS)]
            }
            Msg::Got => {
                model.answered += 1;
                Vec::new()
            }
        }
    }

    fn view(model: &Model) -> Node<Msg> {
        let buttons = (0..BUTTONS).map(|n| {
            el(Tag::Button)
                .set(Attr::Class, format!("b{n}"))
                .click(Msg::Press(n))
                .child(model.answered.to_string())
                .node()
        });
        let rows = ROWS.iter().fold(
            el(Tag::Ul)
                .intent((), |(), _| Msg::Ask)
                .keydown((), |(), _| Some(Msg::Ask)),
            |list, row| {
                list.child(
                    el(Tag::Li)
                        .set(Attr::Data("intent"), *row)
                        .set(Attr::Tabindex, "0")
                        .node(),
                )
            },
        );
        let waiter = el(Tag::Button).set(Attr::Class, "waiter");
        let waiter = if model.waits {
            waiter.set(Attr::Data("waiting"), "true")
        } else {
            waiter.click(Msg::Wait)
        };
        buttons
            .chain([waiter.node()])
            .fold(el(Tag::Div), viewtree::node::El::child)
            .child(rows.node())
            .child(
                el(Tag::Input)
                    .set(Attr::Class, "field")
                    .input((), |(), _| Msg::Ask)
                    .node(),
            )
            .node()
    }
}

impl Hosted for Asking {
    type Told = Told;
    fn told(effect: Wait, mut ask: impl FnMut(Wait) -> Handle) -> Told {
        match effect {
            Wait::Sent(_) => Told::Sent(ask(effect)),
            Wait::Kept(_) => Told::Kept(ask(effect)),
        }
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
    PressWaiter,
    /// A click inside a row, which the list's intent handler takes.
    Tap(usize),
    /// A key with the focus on a row, on the list itself, or nowhere under the list.
    Key(Focus),
    Type,
    Answer(usize),
    LetGo(usize),
}

#[derive(Debug, Clone, Copy)]
enum Focus {
    Row(usize),
    List,
    Nowhere,
}

fn focus() -> impl Strategy<Value = Focus> {
    prop_oneof![
        (0..ROWS.len()).prop_map(Focus::Row),
        Just(Focus::List),
        Just(Focus::Nowhere),
    ]
}

fn op() -> impl Strategy<Value = Op> {
    prop_oneof![
        (0..BUTTONS).prop_map(Op::Press),
        Just(Op::PressWaiter),
        (0..ROWS.len()).prop_map(Op::Tap),
        focus().prop_map(Op::Key),
        Just(Op::Type),
        any::<usize>().prop_map(Op::Answer),
        any::<usize>().prop_map(Op::LetGo),
    ]
}

struct Page {
    host: Host<Asking>,
    dom: Dom,
    /// The painted node of each button, of each row, of the list that holds the rows and of the field.
    buttons: BTreeMap<u8, u32>,
    rows: [u32; ROWS.len()],
    list: u32,
    field: u32,
    waiter: u32,
    /// What each pressed control's press waits for and has not seen answered or let go.
    waiting: BTreeMap<u32, BTreeSet<Handle>>,
    seen: Vec<Handle>,
}

impl Page {
    fn open() -> Self {
        let (host, first) = Host::<Asking>::start("null").expect("flags");
        let mut dom = Dom::default();
        dom.apply(&patch::decode(&first).expect("patches read back"));
        let mut all = Vec::new();
        dom.ids(ROOT, &mut all);
        let with = |name: &str, value: &str| {
            all.iter()
                .copied()
                .find(|id| match &dom.nodes[id] {
                    Shape::Element { attrs, .. } => attrs.get(name).is_some_and(|v| v == value),
                    Shape::Text(_) | Shape::Foreign { .. } | Shape::Block { .. } => false,
                })
                .unwrap_or_else(|| panic!("a node with {name} {value}"))
        };
        let buttons = (0..BUTTONS)
            .map(|n| (n, with("class", &format!("b{n}"))))
            .collect();
        let rows = ROWS.map(|row| with("data-intent", row));
        let list = all
            .iter()
            .copied()
            .find(|id| matches!(&dom.nodes[id], Shape::Element { tag: "ul", .. }))
            .expect("the list");
        let field = with("class", "field");
        let waiter = with("class", "waiter");
        Self {
            host,
            dom,
            buttons,
            rows,
            list,
            field,
            waiter,
            waiting: BTreeMap::new(),
            seen: Vec::new(),
        }
    }

    fn paint(&mut self, bytes: &[u8]) {
        self.dom
            .apply(&patch::decode(bytes).expect("patches read back"));
    }

    /// Sends an event to the handler of `handler`; `pressed` is the control the person pressed, if
    /// the event presses one, and `at` is what the host reports it found.
    fn fire(&mut self, handler: u32, on: On, words: &str, at: Option<u32>, pressed: Option<u32>) {
        let taken = self.host.event(handler, on.code(), words.to_owned(), at);
        if let Some(control) = pressed
            && self.waiting.contains_key(&control)
        {
            assert!(taken.is_none(), "a busy control takes no press");
            return;
        }
        let bytes = taken.expect("a control that is not busy takes a press");
        self.paint(&bytes);
        let told: Vec<Told> =
            serde_json::from_str(&self.host.effects().expect("effects print")).expect("an array");
        let (mut sent, mut kept) = (BTreeSet::new(), BTreeSet::new());
        for told in told {
            match told {
                Told::Sent(ask) => sent.insert(ask),
                Told::Kept(ask) => kept.insert(ask),
            };
        }
        self.seen.extend(sent.iter().chain(&kept));
        let waits = if kept.is_empty() { sent } else { kept };
        if !waits.is_empty()
            && let Some(control) = pressed
        {
            self.waiting.insert(control, waits);
        }
    }

    fn press(&mut self, n: u8) {
        let button = self.buttons[&n];
        self.fire(button, On::Click, "", None, Some(button));
    }

    fn press_the_waiter(&mut self) {
        let button = self.waiter;
        if self.host.model().waits {
            let taken = self
                .host
                .event(button, On::Click.code(), String::new(), None);
            assert!(
                taken.is_none(),
                "a button that waits by the view takes no press"
            );
            return;
        }
        self.fire(button, On::Click, "", None, Some(button));
    }

    fn tap(&mut self, row: usize) {
        let row_id = self.rows[row];
        self.fire(self.list, On::Intent, ROWS[row], Some(row_id), Some(row_id));
    }

    fn key(&mut self, focus: Focus) {
        let (at, pressed) = match focus {
            Focus::Row(row) => (Some(self.rows[row]), Some(self.rows[row])),
            Focus::List => (Some(self.list), None),
            Focus::Nowhere => (None, None),
        };
        self.fire(self.list, On::Keydown, "000a\0", at, pressed);
    }

    fn type_into_the_field(&mut self) {
        self.fire(self.field, On::Input, "words", None, None);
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

    fn carrying(&self, name: &str) -> BTreeSet<u32> {
        let mut all = Vec::new();
        self.dom.ids(ROOT, &mut all);
        all.into_iter()
            .filter(|id| match &self.dom.nodes[id] {
                Shape::Element { attrs, .. } => attrs.get(name).is_some_and(|v| v == "true"),
                Shape::Text(_) | Shape::Foreign { .. } | Shape::Block { .. } => false,
            })
            .collect()
    }

    fn marks_the_waiting(&self) {
        assert_eq!(
            self.carrying("aria-busy"),
            self.waiting.keys().copied().collect(),
            "exactly the pressed controls whose asks wait are marked"
        );
        assert_eq!(
            self.carrying("data-waiting"),
            self.host
                .model()
                .waits
                .then_some(self.waiter)
                .into_iter()
                .collect(),
            "the view's word stands while the view says it"
        );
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
                Op::PressWaiter => page.press_the_waiter(),
                Op::Tap(row) => page.tap(*row),
                Op::Key(focus) => page.key(*focus),
                Op::Type => page.type_into_the_field(),
                Op::Answer(at) => page.answer(*at),
                Op::LetGo(at) => page.let_go(*at),
            }
            page.marks_the_waiting();
        }
    }
}

/// Nothing here says what state it was read at.
impl Frontier for Answer {
    fn at(&self) -> ReadAt {
        ReadAt::Unsaid
    }
}
