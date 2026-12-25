//! The viewer through the JSON host, as a browser drives it: the fragment and the clock in, effects out,
//! an answer by handle, patches back. The host's part is played here, over a fixture store served from
//! loopback and read through `Get`: the program names the objects, the test fetches them, and the program
//! hands the rows to the typesetter in the order of their price.

mod support;

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use prodrome::composed::Composed;
use prodrome::event::{EventKind, Hash, TodoEvent, TodoId};
use prodrome::fold;
use prodrome::fpl::{self, Prodrome, Stores};
use prodrome::groups::{self, Groups, Moves, Plan, Root};
use prodrome::join;
use prodrome::policy::Untrusted;
use prodrome::reference::Todo;
use prodrome::registers::Node;
use prodrome::view::{self, Entry};
use prodrome_wasm_exports::{Opening, Replica, SideReplica};
use prosopon_store::address::{Fragment, Key, Objective, Route};
use prosopon_store::list::{Notice, Unpriced};
use prosopon_viewer::Viewer;
use serde_json::{Value, json};
use support::fixture;
use support::serve::{Got, get, serve};
use viewtree::answer::NO_ANSWER;
use viewtree::dom::{Dom, Shape};
use viewtree::host::Host;
use viewtree::node::On;
use viewtree::part::LIBRARY;
use viewtree::patch::{self, ROOT};

/// The instant the page reads at: a week after the fixtures began, before each of their deadlines.
const NOW: &str = "2026-09-08T09:00:00";

/// The instant the page reads the library's own stores at (`tests/stores`), which were written on 1 to 3 November.
const LATER: &str = "2026-11-10T09:00:00";

/// The directory the page is served from when a scene names no store of its own: it holds none, so the
/// address of such a scene names its stores.
const SITE: &str = "https://page.example.test/";

struct Browser {
    host: Host<Viewer>,
    dom: Dom,
}

impl Browser {
    fn open(hash: &str) -> Self {
        Self::open_at(hash, NOW)
    }

    fn open_at(hash: &str, now: &str) -> Self {
        Self::open_from(SITE, hash, now)
    }

    /// The page served from the directory `base`, at the fragment `hash`.
    fn open_from(base: &str, hash: &str, now: &str) -> Self {
        let flags = json!({"base": base, "hash": hash, "now": now}).to_string();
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
            Got::Unreached => self
                .host
                .input(
                    &json!({"type": "Answered", "ask": ask, "answer": {"type": "Unreached"}})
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

    /// The elements whose attribute `attr` is `value`, in page order.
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

    /// A click on the one element of the class `class`.
    fn click(&mut self, class: &str) {
        let ids = self.with("class", class);
        let [id] = ids[..] else {
            panic!("one element of the class {class}, not {}", ids.len());
        };
        let patches = self.host.event(id, On::Click.code(), String::new(), None);
        self.paint(&patches.expect("a handler"));
    }

    /// The address moves to `hash`, as the host tells the page when the fragment changes.
    fn moved(&mut self, hash: &str) {
        let told = json!({"type": "Moved", "hash": hash}).to_string();
        let patches = self.host.input(&told).expect("an input");
        self.paint(&patches.expect("a move asks nothing"));
    }

    /// Each event of the history as the library says it: its instant, its kind and its writer.
    fn history(&self) -> Vec<String> {
        let at = self.words(&LIBRARY.of("fact"));
        let what = self.words(&LIBRARY.of("item-title"));
        assert_eq!(at.len(), what.len(), "an instant for each event");
        at.iter()
            .zip(what)
            .map(|(at, what)| format!("{at} {what}"))
            .collect()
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
    let (dir, host, _) = fixtures_in();
    (dir, host)
}

/// The fixtures, and the geneses of the two that refer to each other.
fn fixtures_in() -> (PathBuf, std::net::SocketAddr, fixture::Pair) {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("a clock")
        .as_nanos();
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("fixture-{}-{stamp}", std::process::id()));
    let pair = fixture::write_all(&dir).expect("the fixture stores");
    let at = serve(&dir);
    (dir, at, pair)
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

    // The rooted store: each open todo with its price against the root, lowest first, then the groups, which have
    // none; the completed todo is not a row, and the todo in no group has the price 1.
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
    let with_price: Vec<(&str, f64)> = rows
        .iter()
        .filter_map(|r| Some((r["id"].as_str()?, r["price"].as_f64()?)))
        .collect();
    let prices: Vec<f64> = with_price.iter().map(|(_, price)| *price).collect();
    assert!(prices.is_sorted(), "{prices:?}");
    let row = |id: &str| rows.iter().find(|r| r["id"] == id).expect("a row");
    // A group has no price, and its row follows the priced ones.
    for group in ["plan", "build", "docs"] {
        assert_eq!(row(group)["price"], Value::Null, "{group}");
    }
    assert_eq!(with_price.len(), rows.len() - 3);
    assert_eq!(row("errands")["price"], 1.0);
    assert_eq!(groups(row("errands")), Vec::<&str>::new());
    assert_eq!(groups(row("compile")), ["Build it"]);
    assert_eq!(groups(row("lint")), ["Build it", "Write it down"]);
    assert_eq!(groups(row("plan")), Vec::<&str>::new());
    assert_eq!(row("guide")["text"], "Draft the guide");
    assert_eq!(page.words("notice"), Vec::<String>::new());

    // A page served from the store's own directory, at no fragment, lists that store.
    let mut page = Browser::open_from(&format!("http://{host}/rooted/"), "", NOW);
    let rows = page.settle(&loopback(host)).expect("a list");
    assert_eq!(ids(&rows).len(), 8);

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

    // A host that nobody reached: the page says so in the library's words.
    let mut page = Browser::open("#/?gh:ada/fixture/store");
    let words = page.settle(&|_| Got::Unreached).expect_err("no answer");
    assert!(words.contains(NO_ANSWER), "{words}");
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

/// The objects of the stores at `stores`, as the page opens a replica on what hosts serve.
fn objects(stores: &[&Path]) -> Opening {
    let texts: Vec<String> = stores
        .iter()
        .flat_map(|store| std::fs::read_dir(store.join("objects")).expect("the objects"))
        .map(|file| std::fs::read_to_string(file.expect("a file").path()).expect("a print"))
        .collect();
    let sent = serde_json::to_string(&texts).expect("texts print");
    Opening::stranger(&sent).expect("a list of texts")
}

fn library(store: &Path, id: &str) -> Library {
    let replica = Replica::<Composed<Todo>>::composed(objects(&[store]))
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
    let store = fold::prodrome_of(open.first().and_then(|e| e.genesis.as_ref()));
    let now = fpl::instant_of(now);
    let moves = Moves::of(&open);
    let Root::One(root) = Groups::read(&open, now, &set).root(&store) else {
        panic!("the store has one root")
    };
    let plan = Plan::read_with(&open, &(store.clone(), root), now, &moves, &set).expect("a plan");
    let created = |todo: &TodoId| {
        nodes
            .iter()
            .find_map(|node: &Node<TodoEvent<Todo>>| match node.event() {
                Some(TodoEvent {
                    header,
                    kind: EventKind::Created { text, .. },
                }) if &header.todo == todo => Some(text.clone()),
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
                fpl::iso(fpl::instant_of(event.header.at)),
                event.kind_name(),
                event.header.actor.as_str()
            )
        })
        .collect();
    Library {
        price: plan.price(&(store.clone(), id.clone())),
        groups: plan
            .groups_of(&(store, id))
            .map(|(_, group)| created(group).expect("a group's text"))
            .collect(),
        history,
    }
}

/// The price `Plan::read_with` gives each open todo of the stores at `stores`, read together at `NOW` under the group
/// `objective` of the store whose genesis is `genesis`.
fn priced_under(stores: &[&Path], genesis: Hash, objective: &str) -> BTreeMap<String, Option<f64>> {
    let replica = Replica::<Composed<Todo>>::composed(objects(stores))
        .map(SideReplica::of)
        .expect("the stores read");
    let (_, (nodes, definitions)) = replica.read().expect("the stores hold a DAG");
    let now = fpl::datetime_of(fpl::parse_iso(NOW).expect("an instant")).expect("a moment");
    let view::Read { set, entries } =
        view::read_with(nodes, definitions, now, &Untrusted::none(), &Stores::new())
            .expect("a reading");
    let at = (
        Prodrome::Genesis(genesis),
        TodoId::new(objective).expect("an id"),
    );
    let plan = Plan::read_with(
        &entries,
        &at,
        fpl::instant_of(now),
        &Moves::of(&entries),
        &set,
    )
    .expect("a plan");
    entries
        .iter()
        .filter(|e| e.is_open())
        .map(|e| (e.key.as_str().to_owned(), plan.price(&groups::located(e))))
        .collect()
}

#[test]
fn an_objective_prices_the_todos_of_every_listed_store_and_reads_the_others_as_outside_it() {
    let (dir, host, pair) = fixtures_in();
    let store = |name: &str| format!("http://{host}/{name}/");
    let plus = '+';
    let under = |genesis: &Hash, id: &str| format!("{plus}{}/{id}", genesis.to_hex());
    let listed = |hash: &str| {
        let mut page = Browser::open(hash);
        let rows = page.settle(&loopback(host)).expect("a list");
        (page, rows)
    };
    let price = |rows: &[Value], id: &str| {
        rows.iter().find(|r| r["id"] == id).expect("a row")["price"].clone()
    };

    // Under `launch` of `east`, the rows of both stores read what `read_with` gives over the two stores.
    let both = format!("#/?{}&{}", store("east"), store("west"));
    let (page, rows) = listed(&format!("{both}&{}", under(&pair.east, "launch")));
    let expected = priced_under(&[&dir.join("east"), &dir.join("west")], pair.east, "launch");
    assert_eq!(ids(&rows).len(), expected.len());
    for (id, want) in &expected {
        // The order of the entries sums the means in another order, a rounding off.
        match (price(&rows, id).as_f64(), want) {
            (Some(got), Some(want)) => assert!((got - want).abs() < 1e-9, "{id}: {got} and {want}"),
            (None, None) => {}
            (got, want) => panic!("{id}: {got:?} and {want:?}"),
        }
    }
    // `sort-mail` and `rest` raise situations that the objective does not reach, so they read the price 1.
    assert_eq!(price(&rows, "sort-mail"), 1.0);
    assert_eq!(price(&rows, "rest"), 1.0);
    assert_eq!(page.words("notice"), Vec::<String>::new());

    // `load-cargo`, of `west`, is another price under the root of its own store.
    let (_, own) = listed(&both);
    assert_ne!(price(&own, "load-cargo"), price(&rows, "load-cargo"));

    // An objective of a store that the list does not hold is a notice, and the list still shows the store it holds,
    // each action at 1: the absent store reads as the identity.
    let (page, rows) = listed(&format!(
        "#/?{}&{}",
        store("east"),
        under(&pair.west, "crew")
    ));
    assert_eq!(ids(&rows).len(), 5);
    assert_eq!(price(&rows, "build-dock"), 1.0);
    let objective = Objective {
        genesis: pair.west,
        id: TodoId::new("crew").expect("an id"),
    };
    assert_eq!(
        page.words("notice"),
        [Notice::NoObjective { objective }.said(false)]
    );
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
        Fragment::read(SITE, href).map(|f| f.route),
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
    assert_eq!(page.words("in-group"), lint.groups);
    assert_eq!(page.history(), lint.history);
    assert_eq!(lint.history.len(), 2);
    assert_eq!(page.links("to-list"), [format!("#/?{store}")]);

    // A completed todo is held but not in the list: it has no price, and its history ends where it was completed.
    let mut page = Browser::open(&format!("#/todo/release?{store}"));
    page.settle(&loopback(host)).expect("a list");
    let release = library(&dir.join("rooted"), "release");
    assert_eq!(page.history(), release.history);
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

#[test]
fn an_events_note_stands_under_it_as_text_and_a_long_one_opens_in_place() {
    let (_, host) = fixtures();
    let mut page = Browser::open(&format!("#/todo/feed?http://{host}/noted/"));
    page.settle(&loopback(host)).expect("a list");
    assert_eq!(page.history().len(), 5);

    // The notes in the order of the events: the creation has none, and draws nothing under it.
    assert_eq!(
        page.words("note"),
        [
            "Raised: two readers asked for the feed before the release.",
            "The template printed <b>bold</b> and <script>alert(1)</script> as written.",
            "Done in ",
            ", and checked on the mirror.",
        ]
    );
    // The completion's link stands in its words and shows where it goes.
    let done = "https://example.test/ada/feed/pull/12";
    assert_eq!(page.links("link"), [done]);
    assert_eq!(page.words("link"), [done]);

    // The long note is cut by the library's fold. A press opens it where it is, with its link under it.
    let long = page.words("words");
    assert!(long[0].ends_with("feed/issues/7."), "{long:?}");
    assert_eq!(page.with("aria-expanded", "true").len(), 0);
    page.click(&LIBRARY.of("tap unfolds-title"));
    assert_eq!(page.with("aria-expanded", "true").len(), 1);
    let asked = "https://example.test/ada/feed/issues/7";
    assert_eq!(page.links("link"), [asked, done]);
    page.click(&LIBRARY.of("tap unfolds-title"));
    assert_eq!(page.with("aria-expanded", "true").len(), 0);
    assert_eq!(page.links("link"), [done]);
}

/// The library's own stores, written with its command line (the old viewer's fixtures): `alpha` holds `a1` and `a2`,
/// `beta` holds `b1`, which waits on `a1` of `alpha`, and `b2`, and `gamma` holds an `a1` of its own.
fn library_stores() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/stores")
}

/// One open or closed todo of the library's join of the stores named `names`, in the order of its list.
struct Joined {
    /// `<store>/<id>`, or the id alone where the join lists one store.
    key: String,
    open: bool,
    /// The keys of the todos it waits on that the list holds, and the labels of the others.
    waits: Vec<String>,
    by: Vec<String>,
}

fn joined(names: &[&str]) -> Vec<Joined> {
    let addresses = names
        .iter()
        .map(|name| {
            let replica =
                Replica::<Composed<Todo>>::composed(objects(&[&library_stores().join(name)]))
                    .expect("the store reads");
            join::Address {
                dag: replica.read().expect("a DAG").dag.clone(),
                pin: join::Pin::Any,
            }
        })
        .collect();
    let grouped = join::group(addresses);
    let now = fpl::datetime_of(fpl::parse_iso(LATER).expect("an instant")).expect("a moment");
    let listed = join::list(&grouped, now, &Untrusted::none()).expect("a list");
    let key_of = |part: usize, id: &str| {
        let store = names[grouped.stores[grouped.parts[part].store].first];
        if grouped.parts.len() > 1 {
            format!("{store}/{id}")
        } else {
            id.to_owned()
        }
    };
    let keys: Vec<String> = listed
        .lines
        .iter()
        .map(|line| key_of(line.part, line.entry.key.as_str()))
        .collect();
    listed
        .lines
        .iter()
        .zip(&keys)
        .map(|(line, key)| Joined {
            key: key.clone(),
            open: line.entry.is_open(),
            waits: line
                .waits
                .iter()
                .map(|wait| match wait {
                    join::Wait::Loaded { row } => keys[*row].clone(),
                    join::Wait::Unheld { part, key } => key_of(*part, key),
                    join::Wait::Elsewhere { store, entity } => {
                        let store = Hash::new(store.clone()).expect("a genesis");
                        format!("{}…/{entity}", prosopon_store::list::short(&store))
                    }
                })
                .collect(),
            by: line.by.iter().map(|row| keys[*row].clone()).collect(),
        })
        .collect()
}

/// The labels of each wait of a row, as the list hands them to the typesetter.
fn waits(row: &Value) -> Vec<&str> {
    row["waits"]
        .as_array()
        .expect("waits")
        .iter()
        .map(|w| w["label"].as_str().expect("a label"))
        .collect()
}

fn key(row: &Value) -> String {
    format!(
        "{}/{}",
        row["store"].as_str().expect("a store"),
        row["id"].as_str().expect("an id")
    )
}

#[test]
fn stores_list_together_as_the_library_joins_them() {
    let host = serve(&library_stores());
    let store = |name: &str| format!("http://{host}/{name}/");
    let all = format!("#/?{}&{}&{}", store("alpha"), store("beta"), store("gamma"));

    // The rows are the open todos of the library's join, in its order (no store has a root group, so each todo's
    // own value orders them), each named by its store: `alpha` and `gamma` both hold `a1`, and they are two rows.
    let mut page = Browser::open_at(&all, LATER);
    let rows = page.settle(&loopback(host)).expect("a list");
    let library = joined(&["alpha", "beta", "gamma"]);
    let open: Vec<&Joined> = library.iter().filter(|todo| todo.open).collect();
    assert_eq!(
        rows.iter().map(key).collect::<Vec<_>>(),
        open.iter().map(|todo| todo.key.clone()).collect::<Vec<_>>()
    );
    let a1: Vec<&str> = rows
        .iter()
        .filter(|row| row["id"] == "a1")
        .map(|row| row["text"].as_str().expect("a text"))
        .collect();
    assert_eq!(a1.len(), 2, "{a1:?}");
    assert!(a1.contains(&"Ship the parser"), "{a1:?}");
    assert!(
        a1.contains(&"An item with the id of an item of alpha"),
        "{a1:?}"
    );

    // A wait across stores is the row it names, where the list holds it: what the library's join says of each row.
    for (row, todo) in rows.iter().zip(&open) {
        assert_eq!(waits(row), todo.waits, "{}", todo.key);
    }
    assert_eq!(
        library
            .iter()
            .find(|t| t.key == "beta/b1")
            .map(|t| &t.waits),
        Some(&vec!["alpha/a1".to_owned()])
    );
    let row_of = |key: &str| {
        rows.iter()
            .find(|row| self::key(row) == key)
            .expect("a row")
    };
    let waiting_link = row_of("beta/b1")["href"].as_str().expect("a link");
    page.moved(waiting_link);
    assert_eq!(page.words("loaded"), ["alpha/a1"]);
    let waited_link = row_of("alpha/a1")["href"].as_str().expect("a link");
    assert_eq!(
        Fragment::read(SITE, waited_link).map(|f| f.route.to_string()),
        Ok("/todo/alpha/a1".to_owned())
    );
    page.moved(waited_link);
    let by = library
        .iter()
        .find(|t| t.key == "alpha/a1")
        .map(|t| t.by.clone());
    assert_eq!(by.as_deref(), Some(&["beta/b1".to_owned()][..]));
    assert_eq!(page.words("loaded"), ["beta/b1"]);
    assert_eq!(page.words("text"), ["Ship the parser"]);

    // The id alone names the first row that holds it; the part names the one it is in.
    page.moved(&format!(
        "#/todo/a1?{}",
        all.split_once('?').expect("stores").1
    ));
    assert_eq!(
        page.words("text"),
        [
            rows.iter().find(|r| r["id"] == "a1").expect("a row")["text"]
                .as_str()
                .expect("a text")
        ]
    );
    page.moved(&format!(
        "#/todo/gamma/a1?{}",
        all.split_once('?').expect("stores").1
    ));
    assert_eq!(
        page.words("text"),
        ["An item with the id of an item of alpha"]
    );
}

#[test]
fn a_wait_on_a_store_not_listed_and_a_store_not_served_are_said_so() {
    let host = serve(&library_stores());
    let store = |name: &str| format!("http://{host}/{name}/");

    // A wait on a store that the list does not hold is said so, with the store's genesis.
    let mut page = Browser::open_at(&format!("#/?{}", store("beta")), LATER);
    let rows = page.settle(&loopback(host)).expect("a list");
    let alone = joined(&["beta"]);
    let b1 = rows.iter().find(|r| r["id"] == "b1").expect("a row");
    assert_eq!(
        waits(b1),
        alone
            .iter()
            .find(|t| t.key == "b1")
            .map(|t| t.waits.iter().map(String::as_str).collect::<Vec<_>>())
            .expect("b1")
    );
    assert_eq!(b1["waits"][0]["kind"], "elsewhere");

    // A store that cannot be read is a notice, and the other stores list.
    let mut page = Browser::open_at(&format!("#/?{}&{}", store("alpha"), store("absent")), LATER);
    let rows = page.settle(&loopback(host)).expect("a list");
    let alpha: Vec<String> = joined(&["alpha"])
        .into_iter()
        .filter(|todo| todo.open)
        .map(|todo| format!("alpha/{}", todo.key))
        .collect();
    assert_eq!(rows.iter().map(key).collect::<Vec<_>>(), alpha);
    let notices = page.words("notice");
    assert!(
        notices
            .iter()
            .any(|n| n.starts_with("absent: ") && n.contains("has no index.json")),
        "{notices:?}"
    );
}
