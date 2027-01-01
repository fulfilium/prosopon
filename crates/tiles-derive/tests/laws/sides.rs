//! Three applications that know nothing of each other, and the desktop of all three.

use std::num::NonZeroU32;

use proptest::prelude::*;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use tiles::{Address, Application, Home, Page, Px, Ratio, Shape, Share};
use tileshost::{Applications, Dressed};

use crate::page::{Pg, World};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Applications)]
#[applications(derive(Serialize, Deserialize))]
pub enum Screen {
    Notes(Pg),
    Shelf(Shelf),
    Clock(Clock),
}

/// An application of `Screen`, with what the tests ask of each.
pub trait Side:
    World<Kind: Serialize> + Application + Serialize + DeserializeOwned + Into<Screen>
{
    /// The name of its case.
    const CASE: &'static str;

    fn case(self) -> Screen {
        self.into()
    }
}

impl Side for Pg {
    const CASE: &'static str = "Notes";
}
impl Side for Shelf {
    const CASE: &'static str = "Shelf";
}
impl Side for Clock {
    const CASE: &'static str = "Clock";
}

impl World for Screen {
    fn pages() -> BoxedStrategy<Screen> {
        prop_oneof![
            3 => Pg::pages().prop_map(Screen::from),
            3 => Shelf::pages().prop_map(Screen::from),
            1 => Just(Clock.into()),
        ]
        .boxed()
    }

    fn way(self) -> Vec<Screen> {
        match self {
            Screen::Notes(page) => page.way().into_iter().map(Screen::from).collect(),
            Screen::Shelf(page) => page.way().into_iter().map(Screen::from).collect(),
            Screen::Clock(page) => page.way().into_iter().map(Screen::from).collect(),
        }
    }
}

impl Application for Pg {
    const NAME: &'static str = "notes";
}

/// The leaf of one application, and `shelf::Leaf` of another: one name in the declaration of each alone.
pub mod notes {
    #[derive(Debug, Clone, serde::Serialize, ts_rs::TS)]
    pub struct Leaf {
        pub note: String,
    }
}

pub mod shelf {
    #[derive(Debug, Clone, serde::Serialize, ts_rs::TS)]
    pub struct Leaf {
        pub book: String,
    }
}

impl Dressed for Pg {
    type Leaf = notes::Leaf;

    fn leaf(&self) -> notes::Leaf {
        notes::Leaf {
            note: format!("{self:?}"),
        }
    }
}

/// Books, and two halves of each that are one text. Its first page prints what another application's does on the desktop.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Shelf {
    Front,
    Book(u8),
    Half(u8, bool),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OfShelf {
    Front,
    Book,
    Half,
}

impl Page for Shelf {
    type Kind = OfShelf;

    fn kind(&self) -> OfShelf {
        match self {
            Shelf::Front => OfShelf::Front,
            Shelf::Book(_) => OfShelf::Book,
            Shelf::Half(..) => OfShelf::Half,
        }
    }

    fn shape(&self) -> Shape {
        match self {
            Shelf::Front => Shape::Flows { least: Px(240) },
            Shelf::Book(_) => Shape::Flows { least: Px(500) },
            Shelf::Half(..) => Shape::Paged {
                least: Px(300),
                ratio: Ratio {
                    w: NonZeroU32::MIN,
                    h: NonZeroU32::MIN,
                },
            },
        }
    }

    fn share(&self) -> Share {
        match self {
            Shelf::Front => Share::ONE,
            Shelf::Book(_) => Share::THREE,
            Shelf::Half(..) => Share::TWO,
        }
    }

    fn text(&self) -> Shelf {
        match *self {
            Shelf::Half(n, _) => Shelf::Half(n, false),
            Shelf::Front | Shelf::Book(_) => *self,
        }
    }
}

impl Home for Shelf {
    fn home(&self) -> Shelf {
        match *self {
            Shelf::Front | Shelf::Book(_) => Shelf::Front,
            Shelf::Half(n, _) => Shelf::Book(n),
        }
    }
}

impl Address for Shelf {
    fn print(&self) -> String {
        match self {
            Shelf::Front => "/clock".to_owned(),
            Shelf::Book(n) => format!("?book={n}&at=noon"),
            Shelf::Half(n, second) => format!("s/{n}?second={second}"),
        }
    }

    fn parse(s: &str) -> Option<Shelf> {
        let book = |s: &str| Some(Shelf::Book(s.strip_suffix("&at=noon")?.parse().ok()?));
        let half = |s: &str| {
            let (n, second) = s.split_once("?second=")?;
            Some(Shelf::Half(n.parse().ok()?, second.parse().ok()?))
        };
        match s {
            "/clock" => Some(Shelf::Front),
            _ => match s.strip_prefix("?book=") {
                Some(rest) => book(rest),
                None => half(s.strip_prefix("s/")?),
            },
        }
        .filter(|page| page.print() == s)
    }

    /// `up` leads to the list of the page it stands in.
    fn follow(&self, link: &str) -> Option<Shelf> {
        match link {
            "up" => Some(self.home()),
            _ => Shelf::parse(link),
        }
    }
}

impl Application for Shelf {
    const NAME: &'static str = "shelf";
}

impl Dressed for Shelf {
    type Leaf = shelf::Leaf;

    fn leaf(&self) -> shelf::Leaf {
        shelf::Leaf {
            book: format!("{self:?}"),
        }
    }
}

impl World for Shelf {
    fn pages() -> BoxedStrategy<Shelf> {
        prop_oneof![
            1 => Just(Shelf::Front),
            3 => (0u8..4).prop_map(Shelf::Book),
            3 => (0u8..4, any::<bool>()).prop_map(|(n, second)| Shelf::Half(n, second)),
        ]
        .boxed()
    }

    fn way(self) -> Vec<Shelf> {
        match self {
            Shelf::Front => vec![Shelf::Front],
            Shelf::Book(_) => vec![Shelf::Front, self],
            Shelf::Half(n, _) => vec![Shelf::Front, Shelf::Book(n), self],
        }
    }
}

/// One page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Clock;

impl Page for Clock {
    type Kind = ();

    fn kind(&self) {}

    fn shape(&self) -> Shape {
        Shape::Flows { least: Px(200) }
    }

    fn share(&self) -> Share {
        Share::ONE
    }
}

impl Home for Clock {
    fn home(&self) -> Clock {
        Clock
    }
}

impl Address for Clock {
    fn print(&self) -> String {
        String::new()
    }

    fn parse(s: &str) -> Option<Clock> {
        s.is_empty().then_some(Clock)
    }
}

impl Application for Clock {
    const NAME: &'static str = "clock";
}

impl Dressed for Clock {
    type Leaf = ();

    fn leaf(&self) {}
}

impl World for Clock {
    fn pages() -> BoxedStrategy<Clock> {
        Just(Clock).boxed()
    }

    fn way(self) -> Vec<Clock> {
        vec![Clock]
    }
}
