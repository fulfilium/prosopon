//! The invented world of the design note's pictures: todos, mail and a talk. A todo has a part, and
//! a part a step, so a chain is up to four pages long. The prints hold what a query needs and every
//! mark of the address after the head.

use std::fmt::Debug;
use std::num::NonZeroU32;

use proptest::prelude::*;
use serde::{Deserialize, Serialize};
use tiles::{Address, Home, Measures, Page, Px, Ratio, Shape, Share, Size};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    Todos,
    Todo,
    Part,
    Step,
    Mail,
    Letter,
    Ask,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Pg {
    Todos,
    Todo(u8),
    Part(u8),
    Step(u8),
    Mail,
    Letter(u8),
    Ask,
}
use Pg::*;

pub const M: Measures = Measures {
    divider: Px(16),
    bar: Px(24),
    names: Px(44),
    easy: size(340, 380),
    tight: size(210, 150),
    tall: Px(230),
};

/// The desktop beside Home in a window 1440 px wide, and on a phone.
pub const WIDE: Size = size(1228, 771);
pub const PHONE: Size = size(412, 700);

pub const fn size(w: u32, h: u32) -> Size {
    Size { w: Px(w), h: Px(h) }
}

/// Pages that the walks go to.
pub trait World: Home + Copy + Debug + 'static {
    fn pages() -> BoxedStrategy<Self>;
    /// The way from the application to the page, found apart from the library.
    fn way(self) -> Vec<Self>;
}

impl World for Pg {
    fn pages() -> BoxedStrategy<Pg> {
        pages().boxed()
    }

    fn way(self) -> Vec<Pg> {
        way(self)
    }
}

/// The way from the application to `page`, found apart from the library.
pub fn way(page: Pg) -> Vec<Pg> {
    match page {
        Todos => vec![Todos],
        Todo(n) => vec![Todos, Todo(n)],
        Part(n) => vec![Todos, Todo(n), Part(n)],
        Step(n) => vec![Todos, Todo(n), Part(n), Step(n)],
        Mail => vec![Mail],
        Letter(n) => vec![Mail, Letter(n)],
        Ask => vec![Ask],
    }
}

pub fn pages() -> impl Strategy<Value = Pg> {
    prop_oneof![
        1 => Just(Todos),
        3 => (0u8..4).prop_map(Todo),
        2 => (0u8..4).prop_map(Part),
        2 => (0u8..4).prop_map(Step),
        1 => Just(Mail),
        4 => (0u8..12).prop_map(Letter),
        1 => Just(Ask),
    ]
}

impl Page for Pg {
    type Kind = Kind;

    fn kind(&self) -> Kind {
        match self {
            Todos => Kind::Todos,
            Todo(_) => Kind::Todo,
            Part(_) => Kind::Part,
            Step(_) => Kind::Step,
            Mail => Kind::Mail,
            Letter(_) => Kind::Letter,
            Ask => Kind::Ask,
        }
    }

    fn shape(&self) -> Shape {
        let least = |least| Shape::Flows { least: Px(least) };
        match self {
            Todos | Mail => least(280),
            Todo(_) | Letter(_) | Ask => least(420),
            Part(_) => least(340),
            Step(_) => Shape::Paged {
                least: Px(480),
                ratio: Ratio {
                    w: NonZeroU32::new(16).expect("a literal"),
                    h: NonZeroU32::new(9).expect("a literal"),
                },
            },
        }
    }

    fn share(&self) -> Share {
        match self {
            Todos | Mail | Part(_) => Share::ONE,
            Todo(_) | Step(_) | Letter(_) | Ask => Share::TWO,
        }
    }
}

impl Home for Pg {
    fn home(&self) -> Pg {
        match *self {
            Todos | Todo(_) => Todos,
            Part(n) => Todo(n),
            Step(n) => Part(n),
            Mail | Letter(_) => Mail,
            Ask => Ask,
        }
    }
}

const READING: &str = "?at=noon&by=a_b.c-d";

impl Address for Pg {
    fn print(&self) -> String {
        match self {
            Todos => "/todos".to_owned(),
            Todo(n) => format!("/todo/{n}{READING}"),
            Part(n) => format!("/part/{n}"),
            Step(n) => format!("/step.{n}"),
            Mail => "/".to_owned(),
            Letter(n) => format!("/letter/m{n}"),
            Ask => String::new(),
        }
    }

    fn parse(s: &str) -> Option<Pg> {
        let read = |before: &str, after: &str| -> Option<u8> {
            let n = s.strip_prefix(before)?.strip_suffix(after)?;
            n.parse().ok().filter(|k: &u8| k.to_string() == n)
        };
        match s {
            "/todos" => Some(Todos),
            "/" => Some(Mail),
            "" => Some(Ask),
            _ => (read("/todo/", READING).map(Todo))
                .or_else(|| read("/part/", "").map(Part))
                .or_else(|| read("/step.", "").map(Step))
                .or_else(|| read("/letter/m", "").map(Letter)),
        }
    }
}
