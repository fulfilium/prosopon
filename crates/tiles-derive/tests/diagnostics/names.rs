//! Two applications with one name, one whose name begins the other's, a name with a `/`, and an empty one.

#[path = "app/mod.rs"]
#[allow(dead_code)]
mod app;

use tileshost::Applications;

#[derive(Clone, PartialEq, Eq, Applications)]
enum One {
    Todos(app::Todos),
    Mail(app::Mail),
    Post(app::Post),
}

#[derive(Clone, PartialEq, Eq, Applications)]
enum Begins {
    Mailbox(app::Mailbox),
    Mail(app::Mail),
}

#[derive(Clone, PartialEq, Eq, Applications)]
enum Slash {
    Todos(app::Todos),
    Slash(app::Slash),
}

#[derive(Clone, PartialEq, Eq, Applications)]
enum Empty {
    Empty(app::Empty),
}

fn main() {}
