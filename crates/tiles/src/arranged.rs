//! What `arrange` answers: the drawn tiles, the dividers between them and the crumb rows. Together
//! they cover the viewport exactly, without overlap.

use std::ops::Range;

use super::act::Act;
use super::leaf::Id;
use super::panes::Axis;
use super::place::{Place, Scale};
use super::px::{Px, Rect};

/// Each tile and crumb carries its page, so a host joins no id to a page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Arranged<P> {
    /// In the tree's order.
    pub tiles: Vec<Placed<P>>,
    pub dividers: Vec<Divider>,
    /// One for each row that leaves a pane or a page out, outermost first. A row that draws one pane
    /// alone names in its own what that pane leaves out too, so a narrow viewport has one.
    pub rows: Vec<Row<P>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Placed<P> {
    pub id: Id,
    pub page: P,
    pub rect: Rect,
    /// Where the page stands in `rect`: all of it, or a paged leaf's centred page.
    pub fill: Rect,
    pub opens: Opens,
    /// The application whose pane this tile is the first drawn of, while the desk has two panes or
    /// more: what `Act::Leave` of this tile takes away.
    pub closes: Option<P>,
}

/// Where an application stands on this viewport, which says what a press of its name does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stands {
    /// Its pane has the focus.
    Focused,
    /// Its pane is drawn.
    Drawn,
    /// Its pane is on the desk, and not drawn.
    Behind,
    /// On no pane, and `Act::Beside` would draw it beside the page in focus.
    Fits,
    /// On no pane, and there is no room for it beside the page in focus.
    Away,
}

/// Whether a page this tile opens would be drawn beside it, on this viewport.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Opens {
    Beside,
    Over,
}

/// Between two drawn panes, or two drawn pages of a path, with the line in the middle of it;
/// `before` and `after` are the pages nearest the line, which name it in an act.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Divider {
    pub rect: Rect,
    /// The row's or the path's place: each pane's index from the outermost row down.
    pub node: Vec<usize>,
    /// The axis the row is drawn on, which may be the other than its own.
    pub axis: Axis,
    pub before: Id,
    pub after: Id,
    /// Where the line is drawn, along `axis` in the viewport's frame.
    pub at: Px,
    /// Where it may be drawn with every other line where it is and no pane under its least length.
    pub range: Range<Px>,
    /// The other lines that are drawn away from their places (`Act::Slide`).
    pub(crate) others: Vec<(Id, Id, Place)>,
    pub(crate) scale: Scale,
    /// How near a line is taken to a notch, or back to where it was.
    pub(crate) near: Px,
}

/// What a person does with a divider.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pull {
    /// Drags the line there, along the divider's axis in the viewport's frame.
    To(Px),
    /// To the notch before it, or the start of its range where there is none.
    Back,
    /// To the notch after it, or the end of its range where there is none.
    On,
    /// To the start of its range.
    Start,
    /// To the end of its range.
    End,
    /// To the notch after it, and from the last to the first.
    Round,
}

impl Divider {
    /// The act that puts the line where `pull` takes it; `None` where that is where it is drawn
    /// now. A drag stops at the ends of the range. One that ends near where it began is none, and
    /// one that ends near a notch ends on it, so a third is a third in any viewport; near is half
    /// the gap. The notches are the quarters, the thirds and the half of the whole; in a row that
    /// is turned, of the pane the row fills.
    #[must_use]
    pub fn pulled<P>(&self, pull: Pull) -> Option<Act<P>> {
        let to = match pull {
            Pull::To(x) => self.dragged(self.within(x)),
            Pull::Back => {
                let before = self.notches().rev().find(|&(at, _)| at < self.at);
                before.map_or_else(|| self.towards(self.range.start), |(_, p)| Some(p))
            }
            Pull::On => self.next().or_else(|| self.towards(self.range.end)),
            Pull::Start => self.towards(self.range.start),
            Pull::End => self.towards(self.range.end),
            Pull::Round => {
                let first = || self.notches().next().filter(|&(at, _)| at != self.at);
                self.next().or_else(|| first().map(|(_, p)| p))
            }
        };
        to.map(|to| Act::Slide {
            before: self.before,
            after: self.after,
            to,
            others: self.others.clone(),
        })
    }

    /// The place a drag to `x`, in the range, leaves the line at.
    fn dragged(&self, x: Px) -> Option<Place> {
        let from = |at: Px| at.0.abs_diff(x.0);
        if from(self.at) <= self.near.0 {
            return None;
        }
        self.notches()
            .filter(|&(at, _)| from(at) <= self.near.0)
            .min_by_key(|&(at, _)| from(at))
            .map_or_else(|| self.towards(x), |(_, p)| Some(p))
    }

    fn within(&self, x: Px) -> Px {
        x.max(self.range.start).min(self.range.end)
    }

    fn next(&self) -> Option<Place> {
        let after = self.notches().find(|&(at, _)| at > self.at);
        after.map(|(_, p)| p)
    }

    /// The place in the range nearest `x`; `None` where the line is drawn no nearer there than it
    /// is, as where a pane has fewer parts of the whole than pixels.
    fn towards(&self, x: Px) -> Option<Place> {
        let to = self.scale.place_in(x, &self.range);
        let from = |at: Px| at.0.abs_diff(x.0);
        (from(self.within(self.scale.px(to))) < from(self.at)).then_some(to)
    }

    /// Each notch in the range, in order, with where it is drawn.
    fn notches(&self) -> impl DoubleEndedIterator<Item = (Px, Place)> + '_ {
        [(1, 4), (1, 3), (1, 2), (2, 3), (3, 4)]
            .into_iter()
            .map(|(part, whole)| self.scale.span.divided(part, whole))
            .map(|p| (self.scale.px(p), p))
            .filter(|(at, _)| (self.range.start..=self.range.end).contains(at))
    }
}

/// A row's crumbs, every pane or page in order, at the top of the row's rectangle. As many as fit
/// its width are `shown`, and the rest are `more`, with the last shown place given to the overflow.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row<P> {
    pub rect: Rect,
    /// The row's or the path's place: each pane's index from the outermost row down.
    pub node: Vec<usize>,
    /// The axis the row is drawn on, which may be the other than its own.
    pub axis: Axis,
    pub shown: Vec<Crumb<P>>,
    pub more: Vec<Crumb<P>>,
}

/// A page of a path, or a pane of a row. `to` is that page, or the pane's page in focus, for
/// `Act::Focus`. `page` names it: that page, or the pane's application.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Crumb<P> {
    pub to: Id,
    pub page: P,
    pub at: At,
}

/// Where a pane or a page stands against the drawn ones.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum At {
    Before,
    Drawn,
    After,
}
