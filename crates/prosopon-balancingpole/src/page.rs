//! The page: the picture, what its two poles are, and how late the camera's picture comes.

use std::str::FromStr;

use components::{Back, Chosen, Go, choice, column, label, page as shell, section};
use viewtree::node::{Never, foreign};
use viewtree::{Node, Program, view};

/// How late the picture comes. Its number of milliseconds is what the drawing is told.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Late {
    Little,
    Half,
    Most,
}

impl Late {
    const ALL: [Self; 3] = [Self::Little, Self::Half, Self::Most];

    pub(crate) const fn ms(self) -> u16 {
        match self {
            Self::Little => 100,
            Self::Half => 500,
            Self::Most => 800,
        }
    }

    const fn words(self) -> &'static str {
        match self {
            Self::Little => "0.1 s",
            Self::Half => "0.5 s",
            Self::Most => "0.8 s",
        }
    }
}

impl FromStr for Late {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, String> {
        Self::ALL
            .into_iter()
            .find(|late| late.ms().to_string() == text)
            .ok_or_else(|| format!("{text} is no lateness that the page offers"))
    }
}

const LATE: &str = "How late the pictures come";

pub struct Balancing;

impl Program for Balancing {
    type Model = Late;
    type Msg = Late;
    type Effect = Never;
    type Flags = ();
    type Slot = Never;
    type Sub = Never;

    fn init((): ()) -> (Late, Vec<Never>) {
        (Late::Little, Vec::new())
    }

    fn update(late: &mut Late, next: Late) -> Vec<Never> {
        *late = next;
        Vec::new()
    }

    fn view(late: &Late) -> Node<Late> {
        shell(
            "Balancing pole",
            Back::Nowhere,
            column([
                (
                    "pole",
                    view! { Div "pole" [foreign("pole", "pole", late.ms().to_string())] },
                ),
                (
                    "says",
                    label(
                        "Push the pole with a finger. The toy sees its cart only in pictures that come late. The grey cart is \
                         the last picture. The blue pole is where the toy thinks it is now.",
                    ),
                ),
                (
                    "late",
                    section(
                        LATE,
                        choice(
                            LATE,
                            &Chosen::Required(*late),
                            Late::ALL.map(|late| (late, late.words().into())),
                            |late| Go::Act(*late),
                        ),
                    ),
                ),
            ]),
        )
    }
}

impl viewtree::host::Silent for Balancing {}

#[cfg(target_arch = "wasm32")]
viewtree::export_element!(BalancingPage = Balancing);
