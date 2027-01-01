//! A case with no page, with two, and with a named one; no case; a struct; a parameter; and an attribute that is not
//! `derive(..)`.

#[path = "app/mod.rs"]
#[allow(dead_code)]
mod app;

use tileshost::Applications;

#[derive(Clone, PartialEq, Eq, Applications)]
enum Cases {
    Todos(app::Todos),
    Nothing,
    Two(app::Mail, app::Mailbox),
    Named { page: app::Mail },
}

#[derive(Clone, PartialEq, Eq, Applications)]
enum None {}

#[derive(Clone, PartialEq, Eq, Applications)]
struct Struct(app::Todos);

#[derive(Clone, PartialEq, Eq, Applications)]
enum Any<P> {
    Any(P),
}

#[derive(Clone, PartialEq, Eq, Applications)]
#[applications(kind(Debug))]
enum Attribute {
    Todos(app::Todos),
}

fn main() {}
