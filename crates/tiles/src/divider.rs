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
    /// Where it may be put, with every side at the smallest size or more, or at half of what the two have where that
    /// is less. Where a window has another line between two pages of the same kinds, that one moves too, and this
    /// holds for neither.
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

/// What a page may have less than its least length: the parts of three pages are rounded one after
/// another, which can take a pixel.
const ROUNDED: Px = Px(1);

/// Whether a page of `len` stands where it must have `least`.
pub(crate) fn enough(len: Px, least: Px) -> bool {
    len + ROUNDED >= least
}

/// A line that runs the same way inside a side, whose room ends at the moved line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Still<P> {
    pub line: Between<P>,
    pub at: Px,
    pub divides: Divides,
    /// The end of its room that moves.
    pub moves: Side,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Divides {
    /// The rectangle of a split.
    Split(Range<Px>),
    /// Two pages, which have these parts. The one beside the moved line has `had.0` of the `had.1`
    /// parts of that line's room. No pixels: each line of the window stands where all the parts put
    /// it, so what is rounded here moves the lines further along.
    Pages { parts: (u16, u16), had: (u16, u16) },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Gaps {
    pub divider: Px,
    /// The least length of a side.
    pub tight: Px,
}

impl Gaps {
    /// The most that both sides of a line in `sides` can have.
    pub(crate) fn half(self, sides: &Range<Px>) -> Px {
        (sides.end - sides.start - self.divider).halves().0
    }

    /// Where a line in `sides` may be put: each side keeps `tight`, or half of what the two have
    /// where that is less.
    pub(crate) fn places(self, sides: Range<Px>) -> Range<Px> {
        let keeps = self.tight.min(self.half(&sides));
        let (before, after) = self.divider.halves();
        sides.start + keeps + before..sides.end - keeps - after
    }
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
    /// To the notch after it, and from the last to the first. A line at its end goes to the middle,
    /// or as near it as both sides stand.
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
                Drawn::Waits(_) => {
                    let middle = self.drawn_at(Place::HALF);
                    let at = middle.max(self.range.start).min(self.range.end);
                    To::Place(if at == middle {
                        Place::HALF
                    } else {
                        self.place(at)
                    })
                }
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
            // Where the side of the moved line that `s` is in ends, and its parts of that line's room.
            let (edge, has) = match (to, s.moves) {
                (To::Place(place), Side::First) => {
                    (self.drawn_at(place) + after, Place::PARTS - place.parts())
                }
                (To::Place(place), Side::Second) => (self.drawn_at(place) - before, place.parts()),
                (To::Off(Side::First), Side::First) => (self.room.start, Place::PARTS),
                (To::Off(Side::Second), Side::Second) => (self.room.end, Place::PARTS),
                (To::Off(_), _) => return None,
            };
            let side = match s.moves {
                Side::First => s.at - before - edge,
                Side::Second => edge - (s.at + after),
            };
            let stands = s.divides.stands(side, self.gaps.tight);
            stands.then(|| (s.line.clone(), s.place(edge, has)))
        });
        still.collect()
    }
}

impl Divides {
    /// Whether a side of the line with `len` stands, where `tight` is the least of a window.
    fn stands(&self, len: Px, tight: Px) -> bool {
        match self {
            Divides::Split(_) => len >= tight,
            Divides::Pages { .. } => enough(len, tight),
        }
    }
}

impl<P> Still<P> {
    /// The place at which it stands where it does now, when its room ends at `edge` and the page
    /// beside the moved line has `has` of the `Place::PARTS` of that line's room.
    fn place(&self, edge: Px, has: u16) -> Place {
        match &self.divides {
            Divides::Split(room) => {
                let room = match self.moves {
                    Side::First => edge..room.end,
                    Side::Second => room.start..edge,
                };
                Place::nearest(self.at - room.start, room.end - room.start)
            }
            Divides::Pages { parts, had } => {
                let [first, second] = [parts.0, parts.1].map(u64::from);
                let now = u64::from(has) * u64::from(had.1);
                let before = u64::from(Place::PARTS) * u64::from(had.0);
                let (first, second) = match self.moves {
                    Side::First => (first * now, second * before),
                    Side::Second => (first * before, second * now),
                };
                Place::of(first, first + second)
            }
        }
    }
}
