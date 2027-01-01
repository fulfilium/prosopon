//! A desktop on a screen: what a person sees of it, and what each press, touch and address does to it.

use serde::{Deserialize, Serialize};
use tiles::{
    Act, Application, Asked, Desktop, Px, Saved, Size, Spot, Up, act, entry, named, parse, print,
    spot, up,
};
use ts_rs::TS;

use crate::Dressed;
use crate::drawing::{Drawing, Rules, draw};
use crate::hand::{Hand, Touch, Touched};

/// A desktop, the size a person sees it at, the desktop of the history's entry before, whether Home is over it, and the
/// hand at a line. Where the desktop or the size changes the hand lets go, so while it holds a line the desktop is that of
/// the press.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stage<P: Dressed> {
    pub(crate) rules: Rules,
    pub(crate) size: Size,
    desktop: Desktop<P>,
    before: Option<Desktop<P>>,
    front: Front,
    pub(crate) home: HomeStands,
    hand: Hand<P>,
}

/// What is in front: the windows, or Home over them. It is a fact of the history's entry and not of the desktop, so Back
/// closes Home and a reload shows it again.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS, prodrome_json::FromJson,
)]
pub enum Front {
    #[default]
    Windows,
    Home,
}

/// Where Home stands for the person now. The host says it with the room ([`Stage::room`]): a program knows whether it
/// has a Home, and its style sheet where that Home is. Where none comes over the windows, nothing is above an
/// application's first page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub enum HomeStands {
    /// There is none.
    Nowhere,
    /// It comes over the windows when it is asked for.
    Over,
    /// It is beside the windows, always in sight.
    Beside,
}

/// A press on what the drawing names, or on a link in a page. A page is named by its address.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, prodrome_json::FromJson)]
#[serde(tag = "type")]
pub enum Press {
    /// `to`, an address of the desktop, was pressed in the page `from`, or is a name over it.
    Go { from: String, to: String },
    /// `link`, as the application of the page `from` writes it, was pressed in that page.
    Link { from: String, link: String },
    /// It was pressed outside the windows.
    Open { page: String },
    /// × over the window of the page.
    Close { page: String },
    /// The page takes a window of its own, out of the one it is in.
    TakeOut { page: String },
    /// Home's button: it puts Home over the windows where it stands over them, or takes it away.
    Home,
    /// `‹`: one level up (`tiles::up`); at an application's first page, Home where it comes over the windows.
    Up,
    /// ↑ or ↓: `to` comes in the place of `from`, the page in focus ([`Stage::standing`]).
    Turn { from: String, to: String },
    /// The page takes the window it shares with another page, or, where that one was pushed out, brings it back.
    Fill { page: String },
}

/// A link of a page, as the host shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "type")]
pub enum Followed {
    /// `press` is the press on it. `address` is the desktop's address of where it leads, which its `href` takes, so that a
    /// new tab, which has no page to read the link, opens that page.
    Leads { address: String, press: Press },
    /// It leads to no page of this desktop, and is words.
    Nowhere,
}

/// The `href` with which a page of any application mentions a page of the application `A`. A print holds no `~`, so no
/// link of an application to its own pages begins so.
#[must_use]
pub fn mention<A: Application>(page: &A) -> String {
    format!("#~{}", named(page))
}

/// How the desktop moved.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct Step {
    pub entry: Entry,
    /// The desktop's address, which the history's entry takes.
    pub address: String,
    /// What is in front, which the entry takes too.
    pub front: Front,
    /// The page that was open in another window and has come: the press led to what was there.
    pub blinks: Option<String>,
}

/// What the host's history does, as `tiles::Entry` has it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
pub enum Entry {
    Push,
    Replace,
    Back,
}

/// What a touch did.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "type")]
pub enum Answer {
    /// Nothing: it is the browser's.
    Passes,
    /// The desktop is as it was, and may be drawn in another way.
    Draws,
    Steps {
        step: Step,
    },
}

impl<P: Dressed> Stage<P> {
    #[must_use]
    pub fn new(desktop: Desktop<P>, size: Size, rules: Rules) -> Stage<P> {
        Stage {
            rules,
            size,
            desktop,
            before: None,
            front: Front::Windows,
            home: HomeStands::Nowhere,
            hand: Hand::Idle,
        }
    }

    /// The desktop that a device kept, or `first` alone where it kept none or one that does not check. The size of the
    /// room is not known yet ([`Stage::room`]).
    #[must_use]
    pub fn restored(saved: Option<Saved<P>>, first: &P, rules: Rules) -> Stage<P> {
        let desktop = saved.and_then(|saved| tiles::load(saved).ok());
        let desktop = desktop.unwrap_or_else(|| Desktop::new(first));
        Stage::new(desktop, Size { w: Px(0), h: Px(0) }, rules)
    }

    /// What the device keeps of the desktop, as [`Stage::restored`] takes it.
    #[must_use]
    pub fn saved(&self) -> Saved<P> {
        tiles::save(self.desktop())
    }

    #[must_use]
    pub fn desktop(&self) -> &Desktop<P> {
        &self.desktop
    }

    /// The desktop of the history's entry before, where there is one.
    #[must_use]
    pub fn before(&self) -> Option<&Desktop<P>> {
        self.before.as_ref()
    }

    #[must_use]
    pub fn front(&self) -> Front {
        self.front
    }

    /// The room for the windows is of this size now, and Home stands there.
    pub fn room(&mut self, size: Size, home: HomeStands) {
        self.home = home;
        if size != self.size {
            self.size = size;
            self.hand = Hand::Idle;
        }
    }

    /// Where a window opened from the page `from` stands, for an act on what is seen now.
    #[must_use]
    pub fn spot(&self, from: &P) -> Spot<P> {
        spot(&self.desktop, from, self.size, &self.rules.measures)
    }

    /// The history is at the entry with this address and `front`, and the one before it has the address `before`. A page's
    /// own address opens it on the desktop that is there. Answers the desktop's address, which the entry takes; where
    /// `address` names no page the desktop stays.
    pub fn arrives(&mut self, address: &str, before: Option<&str>, front: Front) -> String {
        let read = |address: &str| parse(address, &self.desktop);
        let before = before.and_then(read).and_then(|asked| match asked {
            Asked::Desktop(desktop) => Some(desktop),
            Asked::Page(_) => None,
        });
        let desktop = match read(address) {
            Some(Asked::Desktop(desktop)) => desktop,
            Some(Asked::Page(page)) => {
                let spot = self.spot(self.desktop.focused());
                act(self.desktop.clone(), Act::Open { page, spot })
            }
            None => self.desktop.clone(),
        };
        self.before = before;
        self.front = front;
        self.becomes(desktop);
        print(&self.desktop)
    }

    /// The link whose `href` is `#written`, in the page `from`. A mention is an address of the desktop (`mention`), and
    /// any other link is read by the application of `from`.
    #[must_use]
    pub fn followed(&self, from: &str, written: &str) -> Followed {
        let from = String::from(from);
        let leads = match written.strip_prefix('~') {
            Some(to) => P::parse(to).map(|page| {
                let to = String::from(to);
                (page, Press::Go { from, to })
            }),
            None => P::parse(&from).and_then(|page| {
                let link = String::from(written);
                let to = page.follow(written)?;
                Some((to, Press::Link { from, link }))
            }),
        };
        leads.map_or(Followed::Nowhere, |(to, press)| Followed::Leads {
            address: to.print(),
            press,
        })
    }

    /// `None` where the press leaves the desktop as it is, or names no page.
    pub fn pressed(&mut self, press: &Press) -> Option<Step> {
        let go = |from: P, to: P| Act::Go {
            spot: self.spot(&from),
            from,
            to,
        };
        let act = match press {
            Press::Go { from, to } => go(P::parse(from)?, P::parse(to)?),
            Press::Link { from, link } => {
                let from = P::parse(from)?;
                let to = from.follow(link)?;
                go(from, to)
            }
            // A name in Home over the windows that leads to where the person is closes Home, and is no other step.
            Press::Open { page } => {
                let page = P::parse(page)?;
                let spot = self.spot(self.desktop.focused());
                let stepped = self.does(&Act::Open { page, spot });
                return stepped.or_else(|| self.shut());
            }
            Press::Home => return self.shut().or_else(|| self.comes()),
            Press::Up => match up(&self.desktop) {
                Up::Does { act, .. } => act,
                Up::Home if self.front == Front::Windows => return self.comes(),
                Up::Home => return None,
            },
            Press::Turn { from, to } => Act::Turn {
                from: P::parse(from)?,
                to: P::parse(to)?,
            },
            Press::Fill { page } => return self.fills(&P::parse(page)?),
            Press::Close { page } => Act::Close(P::parse(page)?),
            Press::TakeOut { page } => {
                let page = P::parse(page)?;
                let spot = self.spot(&page);
                Act::TakeOut { page, spot }
            }
        };
        self.does(&act)
    }

    /// `page` gets its window, or the pages that were pushed out of it come back: both lines beside it in one step.
    fn fills(&mut self, page: &P) -> Option<Step> {
        let (beside, first) = self.beside(&self.desktop, page).into_iter().next()?;
        let first = first?;
        let mut to = act(self.desktop.clone(), first.clone());
        // A window is one row or column of pages, so a page has no third line.
        let mut still = self.beside(&to, page).into_iter();
        if let Some((_, Some(second))) = still.find(|(next, _)| *next == beside) {
            to = act(to, second);
        }
        self.comes_to(to, &first)
    }

    /// Home comes over the windows, where that is where it stands.
    fn comes(&mut self) -> Option<Step> {
        (self.home == HomeStands::Over).then(|| self.raise())
    }

    /// Home comes over the windows, as an entry of its own.
    fn raise(&mut self) -> Step {
        self.hand = Hand::Idle;
        self.front = Front::Home;
        self.before = Some(self.desktop.clone());
        self.step(Entry::Push, None)
    }

    /// Home goes, by a step back out of its entry; `None` where it is not over the windows.
    fn shut(&mut self) -> Option<Step> {
        match std::mem::take(&mut self.front) {
            Front::Home => Some(self.step(Entry::Back, None)),
            Front::Windows => None,
        }
    }

    fn step(&self, entry: Entry, blinks: Option<String>) -> Step {
        Step {
            entry,
            address: print(&self.desktop),
            front: self.front,
            blinks,
        }
    }

    /// What a person does at a line.
    pub fn touched(&mut self, touch: &Touch) -> Answer {
        let hand = std::mem::replace(&mut self.hand, Hand::Idle);
        let Touched { hand, did } = hand.touched(touch, &self.desktop, self.size, &self.rules);
        self.hand = hand;
        did.answer(|act| self.does(&act))
    }

    /// `None` where the act leaves the desktop as it is.
    pub fn does(&mut self, did: &Act<P>) -> Option<Step> {
        self.comes_to(act(self.desktop.clone(), did.clone()), did)
    }

    /// The desktop becomes `to`, which `did` made of it, or `did` and what goes with it.
    fn comes_to(&mut self, to: Desktop<P>, did: &Act<P>) -> Option<Step> {
        if to == self.desktop {
            return None;
        }
        let (from, m) = (&self.desktop, &self.rules.measures);
        let entry = match entry(did, self.before.as_ref(), from, &to, self.size, m) {
            tiles::Entry::Push => Entry::Push,
            tiles::Entry::Replace => Entry::Replace,
            tiles::Entry::Back => Entry::Back,
        };
        // A press while Home is over the windows takes Home's entry where something else comes in sight; else that entry
        // goes, and the one before takes the new desktop.
        let entry = match (std::mem::take(&mut self.front), entry) {
            (Front::Windows, entry) => entry,
            (Front::Home, Entry::Push) => Entry::Replace,
            (Front::Home, Entry::Replace | Entry::Back) => Entry::Back,
        };
        let blinks = match did {
            Act::Go { from, to, .. } => self.elsewhere(from, to),
            Act::Open { page, .. } => self.elsewhere(self.desktop.focused(), page),
            Act::TakeOut { .. }
            | Act::Turn { .. }
            | Act::Close(_)
            | Act::Gone(_)
            | Act::Slide(_)
            | Act::Swap(..)
            | Act::Put { .. } => None,
        };
        let from = self.becomes(to);
        match entry {
            Entry::Push => self.before = Some(from),
            // After `Back` the host says what is before the entry it comes to (`arrives`).
            Entry::Replace | Entry::Back => {}
        }
        Some(self.step(entry, blinks))
    }

    /// `page`, where it is open in another window than `from`.
    fn elsewhere(&self, from: &P, page: &P) -> Option<String> {
        let around = self.desktop.around(page);
        (!around.is_empty() && !around.contains(from)).then(|| page.print())
    }

    fn becomes(&mut self, desktop: Desktop<P>) -> Desktop<P> {
        self.hand = Hand::Idle;
        std::mem::replace(&mut self.desktop, desktop)
    }

    /// What the host draws now: the desktop, or during a drag what it becomes if the line is let go there.
    #[must_use]
    pub fn drawing(&self) -> Drawing<P::Leaf> {
        let held = self.hand.holds();
        match self.hand.pull() {
            Some(pull) => {
                let pulled = act(self.desktop.clone(), pull);
                draw(&pulled, self.size, &self.rules, held)
            }
            None => draw(&self.desktop, self.size, &self.rules, held),
        }
    }
}
