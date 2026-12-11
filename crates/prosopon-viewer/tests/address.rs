//! The address grammar's laws, over generated values. The grammar is the library viewer's
//! (`docs/design-viewer-stores.md` there), so its laws are too:
//!
//! 1. print then parse is the identity, for each value made from parts;
//! 2. one form: a text that parses prints as an address that parses to the same value;
//! 3. the address printed is the address fetched: for each `gh:` text that parses, `.` and `..` attacks
//!    included, the URLs the page fetches lie under the owner and repository the text names, with no `.`,
//!    `..` or empty part, which a browser would rewrite;
//! 4. a fragment, whose route is the list or a todo, prints then parses to itself.

use prodrome::event::TodoId;
use proptest::prelude::*;
use prosopon_viewer::address::{
    Address, Base, Fragment, Github, Label, Name, Pin, Ref, Refused, Rev, Route, Whence,
};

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
        Base::read(&text).ok().map(Whence::Base)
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
    prop_oneof![
        Just(Route::List),
        "[a-z0-9_-]{1,40}".prop_map(|id| Route::Todo(TodoId::new(id).expect("an id"))),
    ]
}

proptest! {
    #[test]
    fn what_is_printed_parses_back_to_the_same_address(address in address()) {
        prop_assert_eq!(Address::read(&address.to_string()), Ok(address));
    }

    #[test]
    fn a_fragment_prints_and_parses_to_itself(route in route(), store in address()) {
        let fragment = Fragment { route, store };
        prop_assert_eq!(Fragment::read(&fragment.to_string()), Ok(fragment));
    }

    #[test]
    fn a_base_url_in_any_spelling_has_one_form(text in base_text()) {
        if let Ok(read) = Address::read(&text) {
            prop_assert_eq!(Address::read(&read.to_string()), Ok(read));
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
        let parsed = Address::read(&text);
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

#[test]
fn a_fragment_names_a_route_and_one_store() {
    let read = |hash| Fragment::read(hash).map(|f| f.route);
    assert_eq!(read("#/"), Err(Refused::NoStore));
    assert_eq!(read("#/?"), Err(Refused::NoStore));
    assert_eq!(read("#/?gh:a/b&gh:c/d"), Err(Refused::Several(2)));
    assert_eq!(read("#/?gh:a/b"), Ok(Route::List));
    assert_eq!(
        read("#/todo/build?gh:a/b"),
        Ok(Route::Todo(TodoId::new("build").expect("an id")))
    );
    assert_eq!(
        read("#/todo/Build?gh:a/b"),
        Err(Refused::Todo("Build".to_owned()))
    );
    assert_eq!(read("#/todo/?gh:a/b"), Err(Refused::Todo(String::new())));
    assert_eq!(
        read("#/other?gh:a/b"),
        Err(Refused::Route("/other".to_owned()))
    );
}
