//! The pages, with the address and the names of each. Ada writes notes, a note comes from a letter, and a letter is
//! talked about, so a person goes from one application to the next by a link.

use prodrome_json::FromJson;
use serde::{Deserialize, Serialize};
use tiles::{Address, Home, Page, Px, Shape, Share};
use tileshost::Dressed;
use ts_rs::TS;

/// Which note, and so which letter and which talk: each has the number of the note it is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nth {
    First,
    Second,
    Third,
}

impl Nth {
    pub const ALL: [Nth; 3] = [Nth::First, Nth::Second, Nth::Third];

    #[must_use]
    pub fn number(self) -> &'static str {
        match self {
            Nth::First => "1",
            Nth::Second => "2",
            Nth::Third => "3",
        }
    }

    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Nth::First => "first",
            Nth::Second => "second",
            Nth::Third => "third",
        }
    }
}

/// Written as its address.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, FromJson)]
#[serde(try_from = "String", into = "String")]
pub enum Pane {
    Notes,
    Note(Nth),
    Letters,
    Letter(Nth),
    Talks,
    Talk(Nth),
    Outline,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    Notes,
    Note,
    Letters,
    Letter,
    Talks,
    Talk,
    Outline,
}

/// The first page of each application, in the order of the bar.
pub const APPS: [Pane; 4] = [Pane::Notes, Pane::Letters, Pane::Talks, Pane::Outline];

/// What the page's own code reads of a leaf.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, FromJson, TS)]
pub struct Leaf {
    pub address: String,
    /// What a crumb, a button and "Close" call it.
    pub name: String,
}

impl Pane {
    /// The words at the head of the page.
    #[must_use]
    pub fn title(self) -> String {
        match self {
            Pane::Note(nth) => format!("Ada's {} note", nth.word()),
            Pane::Letter(nth) => format!("Grace's {} letter", nth.word()),
            Pane::Talk(nth) => format!("The talk about the {} letter", nth.word()),
            Pane::Notes | Pane::Letters | Pane::Talks | Pane::Outline => self.name(),
        }
    }

    /// The link to it from another page. Followed in a page it opens beside that page (`Desk::requested`); in a new tab
    /// it is the address of a desk that shows it alone.
    pub(crate) fn link(self) -> String {
        format!("#{}", self.print())
    }

    fn name(self) -> String {
        match self {
            Pane::Notes => "Notes".into(),
            Pane::Note(nth) => format!("Note {}", nth.number()),
            Pane::Letters => "Letters".into(),
            Pane::Letter(nth) => format!("Letter {}", nth.number()),
            Pane::Talks => "Talks".into(),
            Pane::Talk(nth) => format!("Talk {}", nth.number()),
            Pane::Outline => "Outline".into(),
        }
    }
}

impl Page for Pane {
    type Kind = Kind;

    fn kind(&self) -> Kind {
        match self {
            Pane::Notes => Kind::Notes,
            Pane::Note(_) => Kind::Note,
            Pane::Letters => Kind::Letters,
            Pane::Letter(_) => Kind::Letter,
            Pane::Talks => Kind::Talks,
            Pane::Talk(_) => Kind::Talk,
            Pane::Outline => Kind::Outline,
        }
    }

    fn shape(&self) -> Shape {
        Shape::Flows {
            least: Px(match self {
                Pane::Notes | Pane::Letters | Pane::Talks => 280,
                Pane::Note(_) => 560,
                Pane::Letter(_) | Pane::Talk(_) => 360,
                Pane::Outline => 240,
            }),
        }
    }

    fn share(&self) -> Share {
        match self {
            Pane::Note(_) => Share::TWO,
            Pane::Notes
            | Pane::Letters
            | Pane::Letter(_)
            | Pane::Talks
            | Pane::Talk(_)
            | Pane::Outline => Share::ONE,
        }
    }

    fn opens(&self) -> Shape {
        match self {
            Pane::Notes | Pane::Talk(_) => Pane::Note(Nth::First).shape(),
            Pane::Note(_) | Pane::Letters | Pane::Outline => Pane::Letter(Nth::First).shape(),
            Pane::Letter(_) | Pane::Talks => Pane::Talk(Nth::First).shape(),
        }
    }
}

impl Home for Pane {
    fn home(&self) -> Pane {
        match self {
            Pane::Notes | Pane::Note(_) => Pane::Notes,
            Pane::Letters | Pane::Letter(_) => Pane::Letters,
            Pane::Talks | Pane::Talk(_) => Pane::Talks,
            Pane::Outline => Pane::Outline,
        }
    }
}

impl Address for Pane {
    fn print(&self) -> String {
        match self {
            Pane::Notes => "/".into(),
            Pane::Note(nth) => format!("/note/{}", nth.number()),
            Pane::Letters => "/mail".into(),
            Pane::Letter(nth) => format!("/mail/{}", nth.number()),
            Pane::Talks => "/talks".into(),
            Pane::Talk(nth) => format!("/talk/{}", nth.number()),
            Pane::Outline => "/outline".into(),
        }
    }

    fn parse(s: &str) -> Option<Pane> {
        let nth = |s: &str| Nth::ALL.into_iter().find(|nth| nth.number() == s);
        match s {
            "/" => Some(Pane::Notes),
            "/mail" => Some(Pane::Letters),
            "/talks" => Some(Pane::Talks),
            "/outline" => Some(Pane::Outline),
            _ => match s.strip_prefix('/')?.split_once('/')? {
                ("note", n) => nth(n).map(Pane::Note),
                ("mail", n) => nth(n).map(Pane::Letter),
                ("talk", n) => nth(n).map(Pane::Talk),
                (_, _) => None,
            },
        }
    }
}

impl TryFrom<String> for Pane {
    type Error = String;

    fn try_from(address: String) -> Result<Pane, String> {
        Pane::parse(&address).ok_or(address)
    }
}

impl From<Pane> for String {
    fn from(pane: Pane) -> String {
        pane.print()
    }
}

impl Dressed for Pane {
    type Leaf = Leaf;

    fn leaf(&self) -> Leaf {
        Leaf {
            address: self.print(),
            name: self.name(),
        }
    }
}
