//! The viewer through the JSON host, as a browser drives it: the fragment and the clock in, effects out,
//! an answer by handle, patches back. The host's part is played here, over a fixture store served from
//! loopback and read through `Get`: the program names the objects, the test fetches them, and the program
//! hands the rows to the typesetter in the order of their price.

mod support;

use std::cell::RefCell;
use std::path::PathBuf;

use prosopon_viewer::Viewer;
use prosopon_viewer::list::Unpriced;
use serde_json::{Value, json};
use support::fixture;
use support::serve::{Got, get, serve};
use viewtree::dom::{Dom, Shape};
use viewtree::host::Host;
use viewtree::patch::{self, ROOT};

/// The instant the page reads at: a week after the fixtures began, before each of their deadlines.
const NOW: &str = "2026-09-08T09:00:00";

struct Browser {
    host: Host<Viewer>,
    dom: Dom,
}

impl Browser {
    fn open(hash: &str) -> Self {
        let flags = json!({"hash": hash, "now": NOW}).to_string();
        let (host, first) = Host::<Viewer>::start(&flags).expect("flags");
        let mut browser = Self {
            host,
            dom: Dom::default(),
        };
        browser.paint(&first);
        browser
    }

    fn paint(&mut self, bytes: &[u8]) {
        self.dom
            .apply(&patch::decode(bytes).expect("patches read back"));
    }

    fn effects(&mut self) -> Vec<Value> {
        let printed = self.host.effects().expect("effects print");
        serde_json::from_str(&printed).expect("a JSON array")
    }

    fn answer(&mut self, effect: &Value, got: Got) {
        let ask = &effect["ask"];
        let bytes = match got {
            Got::Body(body) => self
                .host
                .reply(&json!({"type": "Answered", "ask": ask}).to_string(), body)
                .expect("a reply"),
            Got::Refused(status) => self
                .host
                .input(
                    &json!({"type": "Answered", "ask": ask, "answer": {"type": "Refused", "status": status, "words": "no"}})
                        .to_string(),
                )
                .expect("an input"),
        };
        self.paint(&bytes.expect("an ask the host holds"));
    }

    /// Does what the program asks of the host until it asks no more, with `serve` as the host that answers each
    /// URL, and answers the rows it hands to be typeset as the typesetter does. The rows, or the words of the
    /// notice that the load failed.
    fn settle(&mut self, serve: &dyn Fn(&str) -> Got) -> Result<Vec<Value>, String> {
        loop {
            let asked = self.effects();
            if let Some(post) = asked.iter().find(|e| e["type"] == "Post") {
                assert_eq!(post["path"], "/typeset/list");
                self.answer(
                    post,
                    Got::Body(json!({"pages": 1}).to_string().into_bytes()),
                );
                return Ok(post["body"].as_array().expect("the rows").clone());
            }
            if let Some(toast) = asked.iter().find(|e| e["type"] == "Toast") {
                return Err(toast["words"].as_str().expect("words").to_owned());
            }
            let gets: Vec<&Value> = asked.iter().filter(|e| e["type"] == "Get").collect();
            assert!(!gets.is_empty(), "the program waits for nothing");
            for effect in gets {
                self.answer(effect, serve(effect["path"].as_str().expect("a path")));
            }
        }
    }

    /// The words of each text node under the elements with this class, in page order.
    fn words(&self, class: &str) -> Vec<String> {
        let mut all = Vec::new();
        self.dom.ids(ROOT, &mut all);
        all.into_iter()
            .filter(|id| matches!(&self.dom.nodes[id], Shape::Element { attrs, .. } if attrs.get("class").is_some_and(|c| c == class)))
            .flat_map(|id| self.dom.kids[&id].clone())
            .filter_map(|kid| match &self.dom.nodes[&kid] {
                Shape::Text(words) => Some(words.clone()),
                Shape::Element { .. } | Shape::Foreign { .. } | Shape::Block { .. } => None,
            })
            .collect()
    }
}

/// The host that serves the fixture stores from loopback: a URL of `host` answers with the file of its path.
fn loopback(host: std::net::SocketAddr) -> impl Fn(&str) -> Got {
    move |url| {
        let path = url
            .strip_prefix(&format!("http://{host}"))
            .expect("the store's host");
        get(host, path)
    }
}

fn fixtures() -> (PathBuf, std::net::SocketAddr) {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("a clock")
        .as_nanos();
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("fixture-{}-{stamp}", std::process::id()));
    fixture::write_all(&dir).expect("the fixture stores");
    let at = serve(&dir);
    (dir, at)
}

fn ids(rows: &[Value]) -> Vec<&str> {
    rows.iter()
        .map(|r| r["id"].as_str().expect("an id"))
        .collect()
}

/// The texts of the groups that name a row.
fn groups(row: &Value) -> Vec<&str> {
    row["groups"]
        .as_array()
        .expect("groups")
        .iter()
        .map(|g| g["text"].as_str().expect("a text"))
        .collect()
}

#[test]
fn the_rooted_store_lists_by_price_with_its_groups_and_the_unrooted_one_by_value_with_a_notice() {
    let (_dir, host) = fixtures();

    // The rooted store: each open todo with its price against the root, lowest first; the completed todo
    // is not a row, and the todo in no group has the price 1 and comes last.
    let mut page = Browser::open(&format!("#/?http://{host}/rooted/"));
    let rows = page.settle(&loopback(host)).expect("a list");
    let mut listed = ids(&rows);
    listed.sort_unstable();
    assert_eq!(
        listed,
        [
            "build", "compile", "docs", "errands", "guide", "lint", "plan", "triage"
        ]
    );
    let prices: Vec<f64> = rows
        .iter()
        .map(|r| r["price"].as_f64().expect("a price"))
        .collect();
    assert!(prices.is_sorted(), "{prices:?}");
    let row = |id: &str| rows.iter().find(|r| r["id"] == id).expect("a row");
    assert_eq!(rows.last().map(|r| &r["id"]), Some(&json!("errands")));
    assert_eq!(row("errands")["price"], 1.0);
    assert_eq!(groups(row("errands")), Vec::<&str>::new());
    assert_eq!(groups(row("compile")), ["Build it"]);
    assert_eq!(groups(row("lint")), ["Build it", "Write it down"]);
    assert_eq!(groups(row("plan")), Vec::<&str>::new());
    assert_eq!(row("guide")["text"], "Draft the guide");
    assert_eq!(page.words("notice"), Vec::<String>::new());

    // The store with no root group: no price, each todo's own value orders the rows, and the page says why.
    let mut page = Browser::open(&format!("#/?http://{host}/unrooted/"));
    let rows = page.settle(&loopback(host)).expect("a list");
    assert_eq!(ids(&rows), ["alpha", "beta"]);
    assert!(rows.iter().all(|r| r["price"].is_null()));
    assert_eq!(page.words("notice"), [Unpriced::NoRoot.notice()]);

    // A host that refuses to list: a plain host with no `index.json` cannot be listed, and GitHub's listing,
    // which a `gh:` store falls back to, refuses a visitor who has used the allowance.
    let mut page = Browser::open(&format!("#/?http://{host}/absent/"));
    let words = page.settle(&loopback(host)).expect_err("a refusal");
    assert!(words.contains("has no index.json"), "{words}");
    assert_eq!(page.words("failed"), [words]);

    let mut page = Browser::open("#/?gh:ada/fixture/store");
    let asked = RefCell::new(Vec::new());
    let words = page
        .settle(&|url| {
            asked.borrow_mut().push(url.to_owned());
            Got::Refused(if url.ends_with("/index.json") {
                404
            } else {
                403
            })
        })
        .expect_err("a refusal");
    assert_eq!(
        asked.into_inner(),
        [
            "https://raw.githubusercontent.com/ada/fixture/HEAD/store/index.json",
            "https://api.github.com/repos/ada/fixture/git/trees/HEAD?recursive=1"
        ]
    );
    assert!(words.contains("a small number of listings"), "{words}");
}
