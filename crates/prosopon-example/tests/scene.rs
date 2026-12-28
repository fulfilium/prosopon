//! The example through the JSON host, as a browser drives it: bytes of patches in, an event by
//! node id, an answer by handle. The one law that costs to get wrong is the keyed list's: a
//! reorder moves the rows' nodes and makes none, so each row keeps its field and its words.

use prosopon_example::ExampleProgram;
use prosopon_example::office;
use prosopon_store::proof::Writer;
use prosopon_store::run::Run;
use serde_json::{Value, json};
use viewtree::On;
use viewtree::dom::{Dom, Shape};
use viewtree::host::Host;
use viewtree::part::LIBRARY;
use viewtree::patch::{self, Patch, ROOT};

struct Browser {
    host: Host<ExampleProgram>,
    dom: Dom,
}

impl Browser {
    fn open() -> Self {
        let store = office::open(Run::from([1; 32]))
            .expect("a store")
            .frame(&viewtree::replica::Needs::everything())
            .expect("a frame");
        let flags = json!({"run": Run::from([2; 32]), "actor": "ada", "epoch": 1_800_000_000_000_u64, "store": store, "device": {"type": "Barred"}, "holder": "Office"});
        let (host, first) = Host::<ExampleProgram>::start(&flags.to_string()).expect("flags");
        let mut browser = Self {
            host,
            dom: Dom::default(),
        };
        browser.paint(&first);
        browser
    }

    fn paint(&mut self, bytes: &[u8]) -> Vec<Patch> {
        let patches = patch::decode(bytes).expect("patches read back");
        self.dom.apply(&patches);
        patches
    }

    /// The nodes with this attribute, in page order.
    fn with(&self, attr: &str, value: &str) -> Vec<u32> {
        let mut all = Vec::new();
        self.dom.ids(ROOT, &mut all);
        all.into_iter()
            .filter(|id| match &self.dom.nodes[id] {
                Shape::Element { attrs, .. } => attrs.get(attr).is_some_and(|v| v == value),
                Shape::Text(_) | Shape::Foreign { .. } | Shape::Block { .. } => false,
            })
            .collect()
    }

    fn event(&mut self, id: u32, on: On, words: &str) -> Vec<Patch> {
        let bytes = self
            .host
            .event(id, on.code(), words.to_owned(), None)
            .expect("a handler");
        self.paint(&bytes)
    }

    fn click(&mut self, class: &str, nth: usize) -> Vec<Patch> {
        let id = self.with("class", class)[nth];
        self.event(id, On::Click, "")
    }

    fn type_into(&mut self, row: &str, words: &str) {
        let id = self.with("data-field", row)[0];
        self.event(id, On::Input, words);
    }

    fn effects(&mut self) -> Vec<Value> {
        let printed = self.host.effects().expect("effects print");
        serde_json::from_str(&printed).expect("a JSON array")
    }

    /// Answers the ask of the effect `effect` with `body`.
    fn answer(&mut self, effect: &Value, body: &Value) {
        let reply = json!({"type": "Answered", "ask": effect["ask"]});
        let bytes = self
            .host
            .reply(&reply.to_string(), body.to_string().into_bytes())
            .expect("a reply")
            .expect("an ask the host holds");
        self.paint(&bytes);
    }

    /// The words of each row's field, in page order.
    fn words(&self) -> Vec<String> {
        self.with("class", "row")
            .into_iter()
            .map(|li| {
                let field = self.dom.kids[&li][0];
                match &self.dom.nodes[&field] {
                    Shape::Element { attrs, .. } => attrs["value"].clone(),
                    Shape::Text(_) | Shape::Foreign { .. } | Shape::Block { .. } => String::new(),
                }
            })
            .collect()
    }

    /// What the page is, as a reader sees it, which a fresh draw must equal.
    fn is_a_fresh_draw(&self) -> bool {
        let mut fresh = Dom::default();
        fresh.apply(&patch::decode(&self.host.fresh()).expect("a fresh draw reads back"));
        fresh.page() == self.dom.page()
    }
}

#[test]
fn a_counter_a_typeset_block_and_rows_that_keep_their_fields() {
    let mut page = Browser::open();
    let first = page.effects();
    assert_eq!(first[0]["path"], "/typeset/0");

    // The counter: a message, an update, and the typeset count asked of the host.
    page.click("increment", 0);
    let asked = page.effects();
    assert_eq!(asked[0]["path"], "/typeset/1");
    let block = &page.with("class", "typeset")[0];
    assert_eq!(page.dom.kids[block].len(), 1);

    // The host's answer fills the block of its own count.
    page.answer(&asked[0], &json!({"html": "<b>1</b>"}));
    assert_eq!(
        page.effects()[0],
        json!({"type": "Rendered", "pairs": [["count/1", "<b>1</b>"]]})
    );

    // The list: a row asks for focus, and each row holds its own words.
    page.click("add", 0);
    assert_eq!(
        page.effects()[0],
        json!({"type": "Focus", "field": "row-0"})
    );
    page.click("add", 0);
    page.effects();
    page.type_into("row-0", "alpha");
    page.type_into("row-1", "beta");
    let nodes = (
        page.with("data-field", "row-0"),
        page.with("data-field", "row-1"),
    );

    // A reorder moves the rows, and each field keeps its node and its words. The Up and Down
    // buttons of the two rows swap between ready and unavailable, so they may be redrawn.
    let patches = page.click(&LIBRARY.of("tap button"), 1);
    assert!(patches.iter().any(|p| matches!(p, Patch::Move { .. })));
    assert_eq!(page.words(), ["beta", "alpha"]);
    assert_eq!(
        (
            page.with("data-field", "row-0"),
            page.with("data-field", "row-1")
        ),
        nodes
    );
    assert!(page.is_a_fresh_draw());
}

/// A refusal reaches the row in the store's words and stays there: the press never waits on the office, the
/// second press is the one the office refuses, and the row names the words and keeps its press.
#[test]
fn a_refused_task_shows_the_office_words_and_keeps_its_press() {
    let mut office = office::open(Run::from([1; 32])).expect("a store");
    let ada = Writer::session(Run::from([2; 32]), "ada", 0).expect("an actor");
    let mut page = Browser::open();
    let texts = |page: &Browser| -> Vec<String> {
        let mut all = Vec::new();
        page.dom.ids(ROOT, &mut all);
        all.into_iter()
            .filter_map(|id| match &page.dom.nodes[&id] {
                Shape::Text(t) => Some(t.clone()),
                _ => None,
            })
            .collect()
    };
    page.click(&LIBRARY.of("button item-press tap"), 1);
    let subs: Vec<Value> =
        serde_json::from_str(&page.host.subs().expect("subs")).expect("a JSON array");
    // The page read the store when it opened, so its send is the last start.
    let posted = subs.last().expect("the send");
    let store = &posted["slot"];
    let sent = posted["source"].to_string();
    let answer = office.send(&ada.actor, &sent).expect("the office answers");
    let reply = json!({"type": "Stored", "ask": store, "at": 0, "whose": "Outside"}).to_string();
    let bytes = page
        .host
        .reply(&reply, answer.into_bytes())
        .expect("reads")
        .expect("heard");
    page.paint(&bytes);
    assert!(
        texts(&page)
            .iter()
            .any(|t| t == prosopon_example::office::WORDS),
        "the office's words are on the row: {:?}",
        texts(&page)
    );
    assert_eq!(texts(&page).iter().filter(|t| *t == "Done").count(), 2);
}
