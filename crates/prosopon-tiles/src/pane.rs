//! The three pages, with the address each prints.

use tiles::{Address, Home, Page, Pin, Px, Shape, Share};
use tileshost::Dressed;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pane {
    Notes,
    Note(u32),
    Outline,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Notes,
    Note,
    Outline,
}

impl Page for Pane {
    type Kind = Kind;

    fn kind(&self) -> Kind {
        match self {
            Pane::Notes => Kind::Notes,
            Pane::Note(_) => Kind::Note,
            Pane::Outline => Kind::Outline,
        }
    }

    fn shape(&self) -> Shape {
        Shape::Flows {
            least: Px(match self {
                Pane::Notes => 280,
                Pane::Note(_) => 560,
                Pane::Outline => 240,
            }),
        }
    }

    fn pin(&self) -> Pin {
        match self {
            Pane::Outline => Pin::Pinned,
            Pane::Notes | Pane::Note(_) => Pin::Free,
        }
    }

    fn share(&self) -> Share {
        match self {
            Pane::Note(_) => Share::TWO,
            Pane::Notes | Pane::Outline => Share::ONE,
        }
    }

    fn opens(&self) -> Shape {
        Pane::Note(0).shape()
    }
}

impl Home for Pane {
    fn home(&self) -> Pane {
        match self {
            Pane::Note(_) => Pane::Notes,
            Pane::Notes | Pane::Outline => self.clone(),
        }
    }
}

impl Address for Pane {
    fn print(&self) -> String {
        match self {
            Pane::Notes => "/".into(),
            Pane::Note(n) => format!("/note/{n}"),
            Pane::Outline => "/outline".into(),
        }
    }

    fn parse(s: &str) -> Option<Pane> {
        match s {
            "/" => Some(Pane::Notes),
            "/outline" => Some(Pane::Outline),
            _ => s.strip_prefix("/note/")?.parse().ok().map(Pane::Note),
        }
    }
}

impl Dressed for Pane {
    type Leaf = String;

    fn leaf(&self) -> String {
        self.print()
    }

    fn href(&self) -> String {
        self.print()
    }
}
