//! A line as the picture draws it, and what a person's pull at it does.

use std::ops::Range;

use super::act::{Act, Between, Slide, To};
use super::place::Place;
use super::px::{Axis, Px, Rect, Side};

/// A line between two drawn windows or pages, or the grey bar of one at its end.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Divider<P> {
    pub rect: Rect,
    /// The sides stand one after another along it.
    pub axis: Axis,
    pub line: Between<P>,
    pub drawn: Drawn,
    /// Where it is, along `axis`.
    pub at: Px,
    /// Where it may be put, with every side at the smallest size or more. Where a window has another
    /// line between two pages of the same kinds, that one moves too, and this holds for neither.
    pub range: Range<Px>,
    /// What it divides, along `axis`.
    pub(crate) room: Range<Px>,
    pub(crate) still: Vec<Still<P>>,
    pub(crate) gaps: Gaps,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Drawn {
    /// Both sides are in sight.
    Between,
    /// It is a grey bar, and this side waits.
    Waits(Side),
}

/// A line that runs the same way inside a side, whose room ends at the moved line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Still<P> {
    pub line: Between<P>,
    pub at: Px,
    pub room: Range<Px>,
    /// The end of its room that moves.
    pub moves: Side,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Gaps {
    pub divider: Px,
    /// The least length of a side.
    pub tight: Px,
}

/// What a person does with a line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pull {
    /// A drag, let go at this length along the line's axis, in the desktop's frame.
    To(Px),
    /// To the stop before it: the notches, the ends of its range, and past them out of sight.
    Back,
    /// To the stop after it.
    On,
    /// To the start of its range.
    Start,
    /// To the end of its range.
    End,
    /// To the notch after it, and from the last to the first. A line at its end goes to the middle.
    Round,
    /// This side out of sight.
    Off(Side),
}

impl<P: Clone> Divider<P> {
    /// The act that puts the line where `pull` takes it; `None` where it is there now. A drag that
    /// ends near where it began is none, one that ends near a notch ends on it, and one that leaves
    /// a side less than half of what it must have pushes that side away; near is half the gap.
    #[must_use]
    pub fn pulled(&self, pull: Pull) -> Option<Act<P>> {
        let to = match pull {
            Pull::To(x) => self.dragged(x)?,
            Pull::Back => self.stops().into_iter().rev().find(|s| s.0 < self.at)?.1,
            Pull::On => self.stops().into_iter().find(|s| s.0 > self.at)?.1,
            Pull::Start => self.placed(self.range.start)?,
            Pull::End => self.placed(self.range.end)?,
            Pull::Round => match self.drawn {
                Drawn::Waits(_) => To::Place(Place::HALF),
                Drawn::Between => {
                    let notches = self.notches();
                    let next = notches.iter().find(|n| n.0 > self.at);
                    next.or(notches.first().filter(|n| n.0 != self.at))?.1
                }
            },
            Pull::Off(side) if self.drawn == Drawn::Waits(side) => return None,
            Pull::Off(side) => To::Off(side),
        };
        Some(Act::Slide(Slide {
            line: self.line.clone(),
            to,
            still: self.carried(to),
        }))
    }

    /// Whether it is the bar of what waits at this edge.
    pub(crate) fn is_at(&self, axis: Axis, side: Side) -> bool {
        self.axis == axis && self.drawn == Drawn::Waits(side)
    }

    fn dragged(&self, x: Px) -> Option<To> {
        let near = self.gaps.divider.halves().0;
        let from = |at: Px| at.0.abs_diff(x.0);
        if from(self.at) <= near.0 {
            return None;
        }
        let midway = |a: Px, b: Px| Px(a.0.midpoint(b.0));
        for (side, past) in [
            (Side::First, x < midway(self.room.start, self.range.start)),
            (Side::Second, x > midway(self.range.end, self.room.end)),
        ] {
            if past {
                return (self.drawn != Drawn::Waits(side)).then_some(To::Off(side));
            }
        }
        let notches = self.notches().into_iter();
        let notch = notches
            .filter(|n| from(n.0) <= near.0)
            .min_by_key(|n| from(n.0));
        notch.map(|n| n.1).or_else(|| self.placed(x))
    }

    /// The place in the range nearest to `x`, where the line is not drawn there now.
    fn placed(&self, x: Px) -> Option<To> {
        let place = self.place(x.max(self.range.start).min(self.range.end));
        let there = self.drawn == Drawn::Between && self.drawn_at(place) == self.at;
        (!there).then_some(To::Place(place))
    }

    fn length(&self) -> Px {
        self.room.end - self.room.start
    }

    fn place(&self, x: Px) -> Place {
        Place::nearest(x - self.room.start, self.length())
    }

    fn drawn_at(&self, place: Place) -> Px {
        self.room.start + place.along(self.length())
    }

    fn notches(&self) -> Vec<(Px, To)> {
        let all = Place::NOTCHES.map(|p| (self.drawn_at(p), To::Place(p)));
        let within = |n: &(Px, To)| (self.range.start..=self.range.end).contains(&n.0);
        all.into_iter().filter(within).collect()
    }

    /// Where the keys stop, in order.
    fn stops(&self) -> Vec<(Px, To)> {
        let end = |x: Px| (x, To::Place(self.place(x)));
        let mut stops = vec![
            (self.room.start, To::Off(Side::First)),
            end(self.range.start),
        ];
        stops.extend(self.notches());
        stops.extend([end(self.range.end), (self.room.end, To::Off(Side::Second))]);
        stops
    }

    /// The part of its new room at which each line inside is drawn where it is now. One that would
    /// leave a side less than it must have is left out: it keeps its part.
    fn carried(&self, to: To) -> Vec<(Between<P>, Place)> {
        let (before, after) = self.gaps.divider.halves();
        let still = self.still.iter().filter_map(|s| {
            // Where the side of the moved line that `s` is in ends, and where the room of `s` does:
            // that of two windows leaves out the gap, and those of pages meet at the line.
            let (edge, end) = match (to, s.moves) {
                (To::Place(place), moves) => {
                    let at = self.drawn_at(place);
                    let edge = match moves {
                        Side::First => at + after,
                        Side::Second => at - before,
                    };
                    match self.line {
                        Between::Windows { .. } => (edge, edge),
                        Between::Pages { .. } => (edge, at),
                    }
                }
                (To::Off(Side::First), Side::First) => (self.room.start, self.room.start),
                (To::Off(Side::Second), Side::Second) => (self.room.end, self.room.end),
                (To::Off(_), _) => return None,
            };
            let (room, side) = match s.moves {
                Side::First => (end..s.room.end, s.at - before - edge),
                Side::Second => (s.room.start..end, edge - (s.at + after)),
            };
            (side >= self.gaps.tight).then(|| {
                let place = Place::nearest(s.at - room.start, room.end - room.start);
                (s.line.clone(), place)
            })
        });
        still.collect()
    }
}
