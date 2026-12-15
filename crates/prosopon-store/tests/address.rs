//! The address grammar's laws, over generated values. The grammar is the library viewer's
//! (`docs/design-viewer-stores.md` there), so its laws are too:
//!
//! 1. print then parse is the identity, for each value made from parts;
//! 2. one form: a text that parses prints as an address that parses to the same value;
//! 3. the address printed is the address fetched: for each `gh:` text that parses, `.` and `..` attacks
//!    included, the URLs the page fetches lie under the owner and repository the text names, with no `.`,
//!    `..` or empty part, which a browser would rewrite;
//! 4. a fragment, whose route is the list or a todo, which names one store or several, and which names an objective
//!    or none, prints then parses to itself;
//! 5. a fragment that names no store means the one store at the page's base URL, and one that names stores
//!    means those alone; a part that starts with `+` is the objective and no store;
//! 6. a base URL is accepted iff it is https, or it is plain http and either on loopback or at the origin the page
//!    was served from over plain http: a page served over https reads no plain http store off loopback.

use prodrome::event::TodoId;
use proptest::prelude::*;
use prosopon_store::address::{
    Address, Base, Fragment, Github, Key, Label, Name, Objective, Part, Pin, Pricing, Ref, Refused,
    Rev, Route, Scope, Served, Stores, Whence,
};

/// The directory a page is served from.
const SITE: &str = "https://example.test/pages/";

/// Text that holds the characters the grammar reserves, beside plain ones and some outside ASCII.
const ANY: &str = "[a-zA-Z0-9._~:$'()*+,;%&=!?#@ é€日-]{1,8}";

fn segment() -> impl Strategy<Value = String> {
    ANY.prop_filter("no slash", |s| !s.contains('/'))
}

fn github() -> impl Strategy<Value = Github> {
    let rev = prop_oneof![
        Just(Rev::Default),
        prop::collection::vec(ANY, 1..3).prop_filter_map("a ref", |parts| Ref::new(
            parts.join("/")
        )
        .ok()
        .map(Rev::Named)),
    ];
    (
        "[A-Za-z0-9][A-Za-z0-9-]{0,38}",
        "[A-Za-z0-9._-]{1,100}",
        rev,
        prop::collection::vec(segment(), 0..4),
    )
        .prop_filter_map("a store in GitHub", |(owner, repo, rev, dir)| {
            Github::new(owner, repo, rev, dir).ok()
        })
}

/// A base URL as a person may write it, with an origin in its odd spellings; it parses to its one form or is refused.
fn base_text() -> impl Strategy<Value = String> {
    let origin = prop::sample::select(vec![
        "https://example.test",
        "https://EXAMPLE.test:443",
        "https://stores.example.test:8443",
        "http://localhost:8000",
        "http://127.0.0.1:9",
        "http://localhost",
    ]);
    let part = prop_oneof![
        ANY.prop_map(|s| s.replace(['%', '?', '#', '/'], "")),
        segment().prop_map(|s| s
            .bytes()
            .map(|b| format!("%{b:02x}"))
            .collect::<Vec<_>>()
            .concat()),
    ];
    (origin, prop::collection::vec(part, 0..4), any::<bool>()).prop_map(|(origin, path, slash)| {
        format!(
            "{origin}/{}{}",
            path.join("/"),
            if slash { "/" } else { "" }
        )
    })
}

fn base() -> impl Strategy<Value = Whence> {
    base_text().prop_filter_map("a base URL", |text| {
        Base::read(&text, &Served::of(SITE)).ok().map(Whence::Base)
    })
}

fn address() -> impl Strategy<Value = Address> {
    let label = prop_oneof![
        Just(Label::Derived),
        "[a-z0-9_-]{1,32}".prop_map(|n| Label::Named(Name::new(&n).expect("a label"))),
    ];
    let pin = prop_oneof![
        3 => Just(Pin::Any),
        1 => "[0-9a-f]{64}".prop_map(|h| Pin::Genesis(prodrome::event::Hash::new(h).expect("a name"))),
    ];
    (
        label,
        prop_oneof![github().prop_map(Whence::Github), base()],
        pin,
    )
        .prop_map(|(label, whence, pin)| Address { label, whence, pin })
}

fn route() -> impl Strategy<Value = Route> {
    let key = (
        prop::option::of("[a-z0-9_-]{1,97}".prop_map(|part| Part::new(&part).expect("a part"))),
        "[a-z0-9_-]{1,40}".prop_map(|id| TodoId::new(id).expect("an id")),
    );
    prop_oneof![
        Just(Route::List),
        key.prop_map(|(part, id)| Route::Todo(Key { part, id })),
    ]
}

fn pricing() -> impl Strategy<Value = Pricing> {
    prop_oneof![
        Just(Pricing::Own),
        ("[0-9a-f]{64}", "[a-z0-9_-]{1,40}").prop_map(|(genesis, id)| Pricing::Under(Objective {
            genesis: prodrome::event::Hash::new(genesis).expect("a name"),
            id: TodoId::new(id).expect("an id"),
        })),
    ]
}

/// One to eight stores, of which no two are named alike.
fn stores() -> impl Strategy<Value = Stores> {
    prop::collection::vec(address(), 1..=8).prop_filter_map("labels told apart", |mut all| {
        let first = all.remove(0);
        Stores::new(first, all).ok()
    })
}

proptest! {
    #[test]
    fn what_is_printed_parses_back_to_the_same_address(address in address()) {
        prop_assert_eq!(Address::read(&address.to_string(), &Served::of(SITE)), Ok(address));
    }

    #[test]
    fn a_fragment_prints_and_parses_to_itself(route in route(), stores in stores(), pricing in pricing()) {
        let fragment = Fragment { route, scope: Scope { stores, pricing } };
        prop_assert_eq!(Fragment::read(SITE, &fragment.to_string()), Ok(fragment));
    }

    #[test]
    fn a_base_url_in_any_spelling_has_one_form(text in base_text()) {
        if let Ok(read) = Address::read(&text, &Served::of(SITE)) {
            prop_assert_eq!(Address::read(&read.to_string(), &Served::of(SITE)), Ok(read));
        }
    }
}

/// The parts of a `gh:` text that a person could write to leave the repository.
fn tricky() -> impl Strategy<Value = String> {
    prop::sample::select(vec![
        ".", "..", "%2e", "%2E%2E", ".%2e", "a", "a%2F..", "%2F", "", "x%00", "%", "%zz", "a..",
        "..a", "é",
    ])
    .prop_map(str::to_owned)
}

proptest! {
    #[test]
    fn a_github_address_fetches_inside_its_repository(
        rev in prop::option::of(prop::collection::vec(tricky(), 1..4)),
        dir in prop::collection::vec(tricky(), 0..4),
    ) {
        let rev = rev.map_or_else(String::new, |parts| format!("@{}", parts.join("%2F")));
        let dir = dir.iter().map(|segment| format!("/{segment}")).collect::<Vec<_>>().concat();
        let text = format!("gh:owner/repo{rev}{dir}");
        let parsed = Address::read(&text, &Served::of(SITE));
        if let Ok(address) = parsed {
            let name = prodrome::event::Hash::new("0".repeat(64)).expect("a name");
            for url in [address.index_url(), address.object_url(&name)] {
                let path = url.strip_prefix("https://raw.githubusercontent.com/").expect("the store's host");
                let parts: Vec<&str> = path.split('/').collect();
                prop_assert_eq!(&parts[..2], &["owner", "repo"]);
                let (file, directories) = parts[2..].split_last().expect("a file");
                prop_assert!(directories.iter().chain([file]).all(|part| !matches!(*part, "" | "." | "..")), "{url}");
            }
        }
    }
}

/// An origin written from its parts, so the law's answer is read from the parts and not from the parser.
#[derive(Debug, Clone)]
struct Where {
    https: bool,
    host: &'static str,
    port: Option<u16>,
}

impl Where {
    fn text(&self) -> String {
        let scheme = if self.https { "https" } else { "http" };
        let port = self
            .port
            .map_or_else(String::new, |port| format!(":{port}"));
        format!("{scheme}://{}{port}/", self.host)
    }

    fn port(&self) -> u16 {
        self.port.unwrap_or(if self.https { 443 } else { 80 })
    }

    fn loopback(&self) -> bool {
        matches!(
            self.host.to_ascii_lowercase().as_str(),
            "localhost" | "127.0.0.1" | "[::1]"
        )
    }

    fn same_origin(&self, other: &Where) -> bool {
        self.https == other.https
            && self.host.eq_ignore_ascii_case(other.host)
            && self.port() == other.port()
    }
}

fn origin() -> impl Strategy<Value = Where> {
    (
        any::<bool>(),
        prop::sample::select(vec![
            "stores.test",
            "STORES.test",
            "other.test",
            "localhost",
            "127.0.0.1",
            "[::1]",
            "192.0.2.7",
        ]),
        prop::sample::select(vec![None, Some(80), Some(443), Some(8080), Some(9)]),
    )
        .prop_map(|(https, host, port)| Where { https, host, port })
}

proptest! {
    #[test]
    fn plain_http_is_read_on_loopback_or_at_the_origin_the_page_came_from_over_http(
        page in origin(),
        store in origin(),
    ) {
        let served = Served::of(&page.text());
        let read = Base::read(&store.text(), &served);
        let allowed = store.https || store.loopback() || (!page.https && page.same_origin(&store));
        prop_assert_eq!(read.is_ok(), allowed, "{} from {}", store.text(), page.text());
        if !allowed {
            prop_assert_eq!(read, Err(Refused::Scheme));
        }
    }
}

#[test]
fn a_fragment_that_names_no_store_means_the_store_at_the_pages_base() {
    let of = |hash| {
        Fragment::read(SITE, hash).map(|f| (f.route.to_string(), f.scope.stores.to_string()))
    };
    let at_base = |route: &str| Ok((route.to_owned(), SITE.to_owned()));
    for hash in ["", "#", "#/", "#/?", "#/?&"] {
        assert_eq!(of(hash), at_base("/"), "{hash:?}");
    }
    assert_eq!(of("#/todo/build"), at_base("/todo/build"));
    assert_eq!(of("#/todo/b/build?"), at_base("/todo/b/build"));
    // A named store is read alone: the base is not added to it.
    let named = "gh:a/b";
    assert_eq!(of("#/?gh:a/b"), Ok(("/".to_owned(), named.to_owned())));
    assert_eq!(
        of("#/todo/build?https://other.test/x/"),
        Ok(("/todo/build".to_owned(), "https://other.test/x/".to_owned()))
    );
    // The base is read only where it is the store, so a page on a host the grammar refuses can still open a link.
    assert_eq!(
        Fragment::read("file:///pages/", "#/?gh:a/b").map(|f| f.scope.stores.to_string()),
        Ok(named.to_owned())
    );
    assert_eq!(Fragment::read("file:///pages/", "#/"), Err(Refused::Scheme));
    // A page served over plain http from a host off this machine opens the store beside it, and reads a plain http
    // store of that origin, and no other host's; over https it reads neither.
    let lan = "http://stores.test:8080/pages/";
    let beside =
        |site: &str, hash: &str| Fragment::read(site, hash).map(|f| f.scope.stores.to_string());
    assert_eq!(beside(lan, "#/"), Ok(lan.to_owned()));
    assert_eq!(
        beside(lan, "#/?http://stores.test:8080/other/"),
        Ok("http://stores.test:8080/other/".to_owned())
    );
    assert_eq!(
        beside(lan, "#/?http://stores.test/other/"),
        Err(Refused::Scheme)
    );
    assert_eq!(
        beside(lan, "#/?http://other.test:8080/"),
        Err(Refused::Scheme)
    );
    assert_eq!(
        beside(lan, "#/?https://other.test/"),
        Ok("https://other.test/".to_owned())
    );
    let secure = "https://stores.test:8080/pages/";
    assert_eq!(beside(secure, "#/"), Ok(secure.to_owned()));
    assert_eq!(
        beside(secure, "#/?http://stores.test:8080/other/"),
        Err(Refused::Scheme)
    );
}

#[test]
fn a_fragment_names_a_route_and_its_stores() {
    let read = |hash| Fragment::read(SITE, hash).map(|f| f.route);
    let key = |part: Option<&str>, id: &str| {
        Route::Todo(Key {
            part: part.map(|part| Part::new(part).expect("a part")),
            id: TodoId::new(id).expect("an id"),
        })
    };
    assert_eq!(read("#/?gh:a/b&gh:c/d"), Ok(Route::List));
    assert_eq!(read("#/?gh:a/b"), Ok(Route::List));
    assert_eq!(read("#/todo/build?gh:a/b"), Ok(key(None, "build")));
    assert_eq!(read("#/todo/b/build?gh:a/b"), Ok(key(Some("b"), "build")));
    assert_eq!(
        read("#/todo/Build?gh:a/b"),
        Err(Refused::Todo("Build".to_owned()))
    );
    assert_eq!(
        read("#/todo/B/build?gh:a/b"),
        Err(Refused::Part("B".to_owned()))
    );
    assert_eq!(read("#/todo/?gh:a/b"), Err(Refused::Todo(String::new())));
    assert_eq!(
        read("#/other?gh:a/b"),
        Err(Refused::Route("/other".to_owned()))
    );

    let stores = |text: &str| Stores::read(SITE, text).map(|s| s.labels());
    let names = |labels: &[&str]| -> Vec<Name> {
        labels
            .iter()
            .map(|l| Name::new(l).expect("a label"))
            .collect()
    };
    // A label the link wrote stays; a derived one is the store's last directory, told apart by `-2`, `-3`.
    assert_eq!(
        stores("gh:a/b/x/store&gh:c/store&mine=gh:d/store&gh:e/f"),
        Ok(names(&["store", "store-2", "mine", "f"]))
    );
    assert_eq!(
        stores("store-2=gh:a/b&gh:c/d/store&gh:e/f/store"),
        Ok(names(&["store-2", "store", "store-3"]))
    );
    assert_eq!(
        stores("http://localhost:8000/&gh:a/b/Odd%20Name.x"),
        Ok(names(&["localhost", "odd-name-x"]))
    );
    assert_eq!(
        stores("x=gh:a/b&x=gh:c/d"),
        Err(Refused::Twice("x".to_owned()))
    );
    let nine = ["gh:a/b"; 9].join("&");
    assert_eq!(stores(&nine), Err(Refused::TooMany(9)));
}

#[test]
fn an_objective_is_the_part_that_starts_with_a_plus_and_no_store() {
    let plus = '+';
    let genesis = "e".repeat(64);
    let objective = Objective {
        genesis: prodrome::event::Hash::new(genesis.clone()).expect("a name"),
        id: TodoId::new("ship").expect("an id"),
    };
    let under = Pricing::Under(objective);
    let read = |hash: &str| {
        Fragment::read(SITE, hash).map(|f| (f.scope.stores.to_string(), f.scope.pricing))
    };
    // The objective may stand anywhere among the stores and leaves them as they are; a store may be labelled `objective`.
    let at = |stores: &str| Ok((stores.to_owned(), under.clone()));
    let part = format!("{plus}{genesis}/ship");
    assert_eq!(
        read(&format!("#/?gh:a/b&gh:c/d&{part}")),
        at("gh:a/b&gh:c/d")
    );
    assert_eq!(read(&format!("#/?{part}&gh:a/b")), at("gh:a/b"));
    assert_eq!(
        read(&format!("#/?objective=gh:a/b&{part}")),
        at("objective=gh:a/b")
    );
    // An objective alone leaves the store at the page's base.
    assert_eq!(read(&format!("#/?{part}")), at(SITE));
    assert_eq!(read("#/?gh:a/b"), Ok(("gh:a/b".to_owned(), Pricing::Own)));
    // One objective, a genesis, a slash and a todo's id.
    let one = |text: &str| Err(Refused::Objective(text.to_owned()));
    assert_eq!(
        read(&format!("#/?gh:a/b&{plus}{genesis}")),
        one(&format!("{plus}{genesis}"))
    );
    assert_eq!(
        read(&format!("#/?{part}&{part}")),
        one(&format!("{part}&{part}"))
    );
}
