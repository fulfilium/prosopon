//! Where the page in focus stands, which the line at the bottom reads: what `‹`, ↑, ↓, Take out and Fill would do now.

use components::{Above, Can, Here, Keys, Offers, Verb, bottom_line, offers};
use serde::{Deserialize, Serialize};
use tiles::{Act, Between, Desktop, Drawn, Pull, Side, Up, picture, up};
use viewtree::{Node, Stroke};

use crate::{Dressed, Front, HomeStands, Press, Stage};

/// What the host tells the line. It is read from the stage, and every press in it is one [`Stage::pressed`] takes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, prodrome_json::FromJson)]
pub struct Standing {
    /// What the page in focus is called.
    pub name: String,
    /// What `‹` leads to.
    pub up: Level,
    /// Where the page, or the thing a list shows, stands among the things of its list.
    pub turn: Turns,
    pub take_out: Option<Press>,
    pub fill: Filling,
    /// While Home is in front, nothing of the page is offered.
    pub front: Front,
}

/// What `‹` leads to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, prodrome_json::FromJson)]
#[serde(tag = "type")]
pub enum Level {
    /// Nothing is above: the page in focus is an application's first, and no Home comes over the windows.
    Nothing,
    /// The page in focus is an application's first, and `‹` brings Home over it.
    Home,
    /// The page that then has the focus: the list over this one, or what comes back when its window closes.
    Page { name: String },
}

/// The place of a thing in its list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, prodrome_json::FromJson)]
#[serde(tag = "type")]
pub enum Turns {
    /// No thing of a list is in sight here.
    Alone,
    /// The thing is the `nth` of `of`. A press is absent at the end, and where every thing past it is open.
    Among {
        previous: Option<Press>,
        next: Option<Press>,
        nth: u32,
        of: u32,
        arrows: Arrows,
    },
}

/// What ↑ and ↓ of the keyboard do. J and K turn in both.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, prodrome_json::FromJson)]
pub enum Arrows {
    /// The list has the focus, and they turn.
    Turn,
    /// The thing has the focus, and they scroll it.
    Scroll,
}

/// What the line between the page in focus and the page beside it can do.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, prodrome_json::FromJson)]
#[serde(tag = "type")]
pub enum Filling {
    Nothing,
    /// The other page leaves the window to this one.
    Fill {
        press: Press,
    },
    /// The page that was pushed out comes back.
    Show {
        press: Press,
    },
}

impl<P: Dressed> Stage<P> {
    /// `among` is the things of a list, in the order it shows them; `name` is what a page is called.
    #[must_use]
    pub fn standing(&self, among: impl Fn(&P) -> Vec<P>, name: impl Fn(&P) -> String) -> Standing {
        let desktop = self.desktop();
        let focus = desktop.focused();
        let up = match up(desktop) {
            Up::Home => match self.home {
                HomeStands::Over => Level::Home,
                HomeStands::Nowhere | HomeStands::Beside => Level::Nothing,
            },
            Up::Does { shows, .. } => Level::Page { name: name(&shows) },
        };
        let turn = self.turns(focus, &among);
        let window = desktop.around(focus);
        let take_out = (window.first() != Some(focus)).then(|| Press::TakeOut {
            page: focus.print(),
        });
        let press = Press::Fill {
            page: focus.print(),
        };
        let fill = match self.beside(desktop, focus).first() {
            Some((Beside::Shown, _)) => Filling::Fill { press },
            Some((Beside::PushedOut, _)) => Filling::Show { press },
            None => Filling::Nothing,
        };
        Standing {
            name: name(focus),
            up,
            turn,
            take_out,
            fill,
            front: self.front(),
        }
    }

    /// The thing ↑ and ↓ turn: the page in focus, or of a list in focus, the thing drawn after it in its window.
    fn turns(&self, focus: &P, among: impl Fn(&P) -> Vec<P>) -> Turns {
        let desktop = self.desktop();
        // A list is a page that has things, which an application's first page need not be alone in.
        let list = !among(focus).is_empty();
        let turned = if list {
            let window = desktop.around(focus);
            let after = window.iter().skip_while(|&page| page != focus).nth(1);
            let drawn = picture(desktop, self.size, &self.rules.measures);
            let mut in_sight = drawn.windows.iter().flat_map(|w| &w.pages);
            after
                .filter(|&page| in_sight.any(|placed| placed.page == *page))
                .cloned()
        } else {
            Some(focus.clone())
        };
        let Some(turned) = turned else {
            return Turns::Alone;
        };
        let things = among(&turned.home());
        let Some(at) = things.iter().position(|thing| *thing == turned) else {
            return Turns::Alone;
        };
        let free = |thing: &&P| desktop.around(thing).is_empty();
        let turn = |to: &P| Press::Turn {
            from: focus.print(),
            to: to.print(),
        };
        let (before, after) = things.split_at(at);
        let count = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
        Turns::Among {
            previous: before.iter().rev().find(free).map(turn),
            next: after.iter().skip(1).find(free).map(turn),
            nth: count(at + 1),
            of: count(things.len()),
            arrows: if list { Arrows::Turn } else { Arrows::Scroll },
        }
    }

    /// What stands beside `page` in its window on `desktop`, each with the pull that gives `page` that page's room, or
    /// brings it back, the pages in sight first. One that only waits for lack of room is neither.
    pub(crate) fn beside(&self, desktop: &Desktop<P>, page: &P) -> Vec<(Beside, Option<Act<P>>)> {
        let lines = picture(desktop, self.size, &self.rules.measures).lines;
        let beside = lines.into_iter().filter_map(|line| {
            let other = match &line.line {
                Between::Pages { second, .. } if second == page => Side::First,
                Between::Pages { first, .. } if first == page => Side::Second,
                Between::Pages { .. } | Between::Windows { .. } => return None,
            };
            let (beside, pull) = match line.drawn {
                Drawn::Between => (Beside::Shown, Pull::Off(other)),
                Drawn::Waits(_) if desktop.ended(&line.line) => (Beside::PushedOut, Pull::Round),
                Drawn::Waits(_) => return None,
            };
            Some((beside, line.pulled(pull)))
        });
        let mut beside: Vec<_> = beside.collect();
        beside.sort_by_key(|(beside, _)| *beside);
        beside
    }
}

/// The other page of a window.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Beside {
    Shown,
    PushedOut,
}

impl Standing {
    /// What the line and the keys offer: `own`, which is what the application does with the page in focus, and then the
    /// desktop's actions. Nothing while Home is over the windows, because the page is then not in sight. `say` is the
    /// application's message for a press.
    #[must_use]
    pub fn offers<M: Clone + 'static>(
        &self,
        own: Offers<M>,
        say: impl Fn(Press) -> M,
    ) -> Offers<M> {
        if self.front == Front::Home {
            return Offers::default();
        }
        let now = |press: Press| Can::now(say(press));
        let up = match self.up {
            Level::Nothing => Offers::default(),
            Level::Home | Level::Page { .. } => offers![Verb::UP => now(Press::Up)],
        };
        let turn = match &self.turn {
            Turns::Alone => Offers::default(),
            Turns::Among {
                previous,
                next,
                arrows,
                ..
            } => {
                let previous = previous.clone().map_or_else(|| Can::not("First"), now);
                let next = next.clone().map_or_else(|| Can::not("Last"), now);
                let turn = offers![Verb::PREVIOUS => previous, Verb::NEXT => next];
                match arrows {
                    Arrows::Turn => turn,
                    Arrows::Scroll => turn.without(&[Stroke::Up, Stroke::Down]),
                }
            }
        };
        let take_out = match &self.take_out {
            Some(press) => offers![Verb::TAKE_OUT => now(press.clone())],
            None => Offers::default(),
        };
        let fill = match &self.fill {
            Filling::Nothing => Offers::default(),
            Filling::Fill { press } => offers![Verb::FILL => now(press.clone())],
            Filling::Show { press } => offers![Verb::SHOW_BESIDE => now(press.clone())],
        };
        own.then(up).then(turn).then(take_out).then(fill)
    }

    /// The line at the bottom, of the keys of the page's [`Standing::offers`].
    #[must_use]
    pub fn line<M: Clone + 'static>(&self, keys: &Keys<M>) -> Node<M> {
        let above = match &self.up {
            Level::Nothing => Above::Nothing,
            Level::Home => Above::Home,
            Level::Page { name } => Above::Page(name),
        };
        let of = match self.turn {
            Turns::Alone => None,
            Turns::Among { nth, of, .. } => Some((nth, of)),
        };
        bottom_line(
            keys,
            Here {
                above,
                of,
                name: &self.name,
            },
        )
    }
}
