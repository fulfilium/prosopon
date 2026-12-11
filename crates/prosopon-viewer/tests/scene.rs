//! The viewer through the JSON host, as a browser drives it: the fragment and the clock in, effects out,
//! an answer by handle, patches back. The host's part is played here, over a fixture store served from
//! loopback and read through `Get`: the program names the objects, the test fetches them, and the program
//! hands the rows to the typesetter in the order of their price.

mod support;

use std::cell::RefCell;
use std::path::{Path, PathBuf};

use prodrome::composed::Composed;
use prodrome::event::{Hash, TodoEvent, TodoId};
use prodrome::fold;
use prodrome::fpl::{self, Env, Stores};
use prodrome::groups::Plan;
use prodrome::policy::Untrusted;
use prodrome::reference::Todo;
use prodrome::registers::Node;
use prodrome::view::{self, Entry};
use prodrome_wasm_exports::{Replica, Sender, SideReplica};
use prosopon_viewer::Viewer;
use prosopon_viewer::address::{Fragment, Key, Route};
use prosopon_viewer::list::{Object, Unpriced};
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

    /// The `href` of each element with this class, in page order.
    fn links(&self, class: &str) -> Vec<String> {
        let mut all = Vec::new();
        self.dom.ids(ROOT, &mut all);
        all.into_iter()
            .filter_map(|id| match &self.dom.nodes[&id] {
                Shape::Element { attrs, .. } if attrs.get("class").is_some_and(|c| c == class) => {
                    attrs.get("href").cloned()
                }
                _ => None,
            })
            .collect()
    }

    /// The address moves to `hash`, as the host tells the page when the fragment changes.
    fn moved(&mut self, hash: &str) {
        let told = json!({"type": "Context", "hash": hash}).to_string();
        let patches = self.host.input(&told).expect("an input");
        self.paint(&patches.expect("a context the host holds"));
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

/// The name of the object of the store at `store` whose print holds `text`.
fn object_saying(store: &Path, text: &str) -> String {
    std::fs::read_dir(store.join("objects"))
        .expect("the objects")
        .map(|file| file.expect("a file").path())
        .find(|path| std::fs::read_to_string(path).is_ok_and(|print| print.contains(text)))
        .and_then(|path| Some(path.file_stem()?.to_str()?.to_owned()))
        .expect("an object that says it")
}

/// GitHub as the host of the store at `store`, as the directory `store` of the repository `ada/fixture`: it has no
/// `index.json`, lists the files of the repository (a file of another directory among them), and serves every object
/// but `unserved`.
fn github(store: &Path, unserved: &str) -> impl Fn(&str) -> Got {
    const RAW: &str = "https://raw.githubusercontent.com/ada/fixture/HEAD/store/";
    let objects = store.join("objects");
    let files: Vec<Value> = std::fs::read_dir(&objects)
        .expect("the objects")
        .map(|file| {
            file.expect("a file")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .map(|file| json!({"path": format!("store/objects/{file}"), "type": "blob"}))
        .chain([
            json!({"path": "README.md", "type": "blob"}),
            json!({"path": format!("other/objects/{}.py", "0".repeat(64)), "type": "blob"}),
        ])
        .collect();
    let tree = json!({"tree": files, "truncated": false}).to_string();
    let unserved = unserved.to_owned();
    move |url| {
        if url == "https://api.github.com/repos/ada/fixture/git/trees/HEAD?recursive=1" {
            Got::Body(tree.clone().into_bytes())
        } else if let Some(file) = url.strip_prefix(&format!("{RAW}objects/")) {
            if file.starts_with(&unserved) {
                Got::Refused(404)
            } else {
                Got::Body(std::fs::read(objects.join(file)).expect("an object"))
            }
        } else {
            assert_eq!(url, format!("{RAW}index.json"));
            Got::Refused(404)
        }
    }
}

/// The page lists the store without the todo `name` was the print of, and says above the list that the object is left
/// out for `why`, with the one object that rests on it.
fn left_out(page: &Browser, rows: &[Value], name: &str, why: &str) {
    assert_eq!(
        sorted(rows),
        [
            "build", "compile", "docs", "guide", "lint", "plan", "triage"
        ]
    );
    let notices = page.words("left-out");
    assert_eq!(notices.len(), 1, "{notices:?}");
    assert!(
        notices[0].starts_with(&format!("object {} is left out: {why}", &name[..12])),
        "{notices:?}"
    );
    assert!(
        notices[0].ends_with(", and 1 object that rests on it is left out with it"),
        "{notices:?}"
    );
}

fn sorted(rows: &[Value]) -> Vec<&str> {
    let mut ids = ids(rows);
    ids.sort_unstable();
    ids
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
fn the_store_lists_what_the_library_keeps_and_says_what_it_leaves_out() {
    let (dir, host) = fixtures();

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

    // An object that does not hash to its name is left out with what rests on it (its `SpecRevised`), and an
    // object the host does not serve is left out the same way, in a `gh:` store that GitHub's tree lists. The page
    // names each above the list, and the rest of the store lists.
    let name = object_saying(&dir.join("rooted"), "Water the plants");
    let mut page = Browser::open(&format!("#/?http://{host}/tampered/"));
    let rows = page.settle(&loopback(host)).expect("a list");
    left_out(
        &page,
        &rows,
        &name,
        "does not hash to its own name (tampered/corrupt)",
    );
    let mut page = Browser::open("#/?gh:ada/fixture/store");
    let rows = page
        .settle(&github(&dir.join("rooted"), &name))
        .expect("a list");
    left_out(&page, &rows, &name, "the host did not serve it");

    // A pin: the store that holds the genesis lists, and one that does not fails the load, saying which it holds.
    let genesis = object_saying(&dir.join("rooted"), "Genesis(");
    let mut page = Browser::open(&format!("#/?http://{host}/rooted/!{genesis}"));
    assert_eq!(
        page.settle(&loopback(host)).expect("a list").len(),
        8,
        "the pinned store lists"
    );
    let unheld = "e".repeat(64);
    let mut page = Browser::open(&format!("#/?http://{host}/rooted/!{unheld}"));
    let words = page.settle(&loopback(host)).expect_err("a refusal");
    assert_eq!(
        words,
        format!(
            "the link expects the genesis {}, and this store holds {}",
            &unheld[..12],
            &genesis[..12]
        )
    );
    assert_eq!(page.words("failed"), [words]);
}

/// What the library says of the todo `id` of the store at `store`, read as the page reads it, at `NOW`.
struct Library {
    price: Option<f64>,
    groups: Vec<String>,
    /// Each event of its entry, in the entry's own order, as `<at> <kind> by <actor>`.
    history: Vec<String>,
}

fn library(store: &Path, id: &str) -> Library {
    let objects: Vec<Object> = std::fs::read_dir(store.join("objects"))
        .expect("the objects")
        .map(|file| {
            let path = file.expect("a file").path();
            let name = path.file_stem().and_then(|n| n.to_str()).expect("a name");
            let text = std::fs::read_to_string(&path).expect("a print");
            Object::new(&Hash::new(name.to_owned()).expect("a hash"), text)
        })
        .collect();
    let sent = serde_json::to_string(&objects).expect("objects print");
    let replica = Replica::<Composed<Todo>>::composed(&sent, Sender::Stranger)
        .map(SideReplica::of)
        .expect("the store reads");
    let (_, (nodes, definitions)) = replica.read().expect("the store holds a DAG");
    let now = fpl::datetime_of(fpl::parse_iso(NOW).expect("an instant")).expect("a moment");
    let view::Read { set, entries } =
        view::read_with(nodes, definitions, now, &Untrusted::none(), &Stores::new())
            .expect("a reading");
    let id = TodoId::new(id).expect("an id");
    let open: Vec<Entry<TodoEvent<Todo>>> =
        entries.iter().filter(|e| e.is_open()).cloned().collect();
    let none = Env::new();
    let env = open
        .first()
        .and_then(|e| set.member(&fold::prodrome_of(e.genesis.as_ref())))
        .map_or(&none, |member| &member.env);
    let plan = Plan::read(&open, env, fpl::instant_of(now)).expect("a plan");
    let created = |todo: &TodoId| {
        nodes
            .iter()
            .find_map(|node: &Node<TodoEvent<Todo>>| match node.event() {
                Some(TodoEvent::Created(created)) if &created.todo == todo => {
                    Some(created.text.clone())
                }
                _ => None,
            })
    };
    let entry = entries.iter().find(|e| e.key == id).expect("an entry");
    let history = entry
        .stream
        .iter()
        .map(|name| {
            let event = nodes
                .iter()
                .find(|node| node.name() == name)
                .and_then(Node::event)
                .expect("the event of an object of the stream");
            format!(
                "{} {} by {}",
                fpl::iso(fpl::instant_of(event.at())),
                event.kind_name(),
                event.actor().as_str()
            )
        })
        .collect();
    Library {
        price: plan.price(&id),
        groups: plan
            .groups_of(&id)
            .map(|group| created(group).expect("a group's text"))
            .collect(),
        history,
    }
}

#[test]
fn a_todos_page_shows_what_the_library_reads_of_its_entry() {
    let (dir, host) = fixtures();
    let store = format!("http://{host}/rooted/");

    // The list's own link to a todo is the address the page moves to, and the page there says what the library
    // reads: the todo's price and groups, and each event of its entry, in order.
    let mut page = Browser::open(&format!("#/?{store}"));
    let rows = page.settle(&loopback(host)).expect("a list");
    let row = rows.iter().find(|r| r["id"] == "lint").expect("a row");
    let href = row["href"].as_str().expect("a link");
    assert_eq!(
        Fragment::read(href).map(|f| f.route),
        Ok(Route::Todo(Key {
            part: None,
            id: TodoId::new("lint").expect("an id")
        }))
    );
    page.moved(href);
    let lint = library(&dir.join("rooted"), "lint");
    assert_eq!(page.words("text"), ["Fix the lints"]);
    assert_eq!(
        page.words("price"),
        [format!(
            "Price {:.2}, where lower is more urgent",
            lint.price.expect("a price")
        )]
    );
    let listed = row["price"].as_f64().expect("a price");
    assert!((lint.price.expect("a price") - listed).abs() < 1e-12);
    assert_eq!(page.words("group"), lint.groups);
    assert_eq!(page.words("event"), lint.history);
    assert_eq!(lint.history.len(), 2);
    assert_eq!(page.links("to-list"), [format!("#/?{store}")]);

    // A completed todo is held but not in the list: it has no price, and its history ends where it was completed.
    let mut page = Browser::open(&format!("#/todo/release?{store}"));
    page.settle(&loopback(host)).expect("a list");
    let release = library(&dir.join("rooted"), "release");
    assert_eq!(page.words("event"), release.history);
    assert!(
        release
            .history
            .last()
            .is_some_and(|e| e.contains("Completed"))
    );
    assert_eq!(
        page.words("price"),
        ["No longer open, so it is not in the list and has no price"]
    );

    // A store with no root says why the todo has no price, as the list does.
    let mut page = Browser::open(&format!("#/todo/alpha?http://{host}/unrooted/"));
    page.settle(&loopback(host)).expect("a list");
    assert_eq!(page.words("price"), [Unpriced::NoRoot.notice()]);

    // An id the store does not hold: the page says so, and the list is one link away.
    let mut page = Browser::open(&format!("#/todo/nonesuch?{store}"));
    page.settle(&loopback(host)).expect("a list");
    assert_eq!(
        page.words("not-held"),
        ["The store holds no todo nonesuch."]
    );
    assert_eq!(page.words("text"), Vec::<String>::new());
    assert_eq!(page.links("to-list"), [format!("#/?{store}")]);
}
