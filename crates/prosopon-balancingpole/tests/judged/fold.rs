//! A term of the Prodrome as signals of a circuit whose input is the time (`docs/circuit-language.md` §11).

use circuits::numbers::{Circuit, Numbers, Sheet, Signal};
use circuits::{On, Values, choose, define};
use prodrome::fpl::{Delta, Instant, div_delta, us_of};
use prodrome::term::{Bodies, Closed, CurvePoint, ExpandedF, KernelF, LIMIT, Term, expand};
use prosopon_balancingpole::world::Truth;

pub type Wide<'p> = Signal<'p, Truth, f64>;
/// A number, and whether there is one.
pub type Maybe<'p> = (Wide<'p>, Signal<'p, Truth, bool>);

/// What a circuit is told beside the time, each a number that may be missing: when [`EVENT`] was completed, when it was
/// cancelled, when [`TODO`] was last tended, and the two things that a term may refer to.
pub type Told = (
    (f64, bool),
    (f64, bool),
    (f64, bool),
    (f64, bool),
    (f64, bool),
);
type Hears<'p> = <Told as Values<Numbers>>::Signals<'p, Truth>;
pub const TOLD: <Told as Values<Numbers>>::Names = (
    ("done", "is_done"),
    ("cancelled", "is_cancelled"),
    ("tended", "is_tended"),
    ("upright", "has_upright"),
    ("centred", "has_centred"),
);
pub const EVENT: &str = "report";
pub const TODO: &str = "water";

/// A term whose names a circuit is told of.
#[derive(Debug)]
pub enum Judgment {
    Upright,
    Centred,
    Layer(Box<KernelF<Judgment>>),
}

#[derive(Debug)]
pub struct Untold;

impl Judgment {
    pub fn of(term: &Term) -> Result<Self, Untold> {
        expand(term, Bodies::none(), LIMIT).try_cata(|layer| match layer {
            ExpandedF::Ref {
                store: None,
                entity,
            } if entity == TOLD.3.0 => Ok(Self::Upright),
            ExpandedF::Ref {
                store: None,
                entity,
            } if entity == TOLD.4.0 => Ok(Self::Centred),
            ExpandedF::Ref { .. } | ExpandedF::Unexpanded(_) => Err(Untold),
            ExpandedF::Kernel(KernelF::After { event, .. }) if event != EVENT => Err(Untold),
            ExpandedF::Kernel(KernelF::Recur { todo, .. }) if todo != TODO => Err(Untold),
            ExpandedF::Kernel(layer) => Ok(Self::Layer(Box::new(layer))),
        })
    }

    /// The term without its names: each says the value that it has now.
    pub fn closed(&self, upright: Option<f64>, centred: Option<f64>) -> Closed {
        let said =
            |value: Option<f64>| value.map_or(KernelF::Absent, |value| KernelF::Flat { value });
        Closed::new(match self {
            Self::Upright => said(upright),
            Self::Centred => said(centred),
            Self::Layer(layer) => layer.map(|child| child.closed(upright, centred)),
        })
    }

    /// What `fulfillment` gives of it at the time `t`.
    pub fn at<'p>(&self, p: Sheet<'p>, t: Wide<'p>, told: Hears<'p>) -> Maybe<'p> {
        let (done, cancelled, tended, upright, centred) = told;
        let some = |value| (value, p.always(true));
        let layer = match self {
            Self::Upright => return upright,
            Self::Centred => return centred,
            Self::Layer(layer) => &**layer,
        };
        let here = |child: &Self| child.at(p, t, told);
        // A child that was written for `anchor`, moved to what happened at `since`.
        let slid = |child: &Self, anchor: &Instant, since| {
            child.at(p, t + (micros(*anchor) - since), told)
        };
        match layer {
            KernelF::Flat { value } => some(p.always(*value)),
            KernelF::Absent => (p.always(0.0), p.always(false)),
            KernelF::Decay {
                start,
                end,
                end_date,
                lead_up,
                start_date,
            } => {
                let (due, lead) = (micros(*end_date), span(*lead_up));
                let opens = due - lead;
                let line = (start - end) * (1.0 - (t - opens) / lead) + *end;
                let begun = choose(t.below(opens), 0.98, choose(t.above(due), *end, line));
                some(match start_date {
                    Some(start) => choose(t.below(micros(*start)), 1.0, begun),
                    None => begun,
                })
            }
            KernelF::Curve { points } => some(curve(p, t, points)),
            KernelF::Conj { terms, .. } if terms.is_empty() => some(p.always(0.5)),
            KernelF::Conj { terms, p: power } => {
                mean(p, terms.iter().map(|child| (1.0, here(child))), *power)
            }
            KernelF::Mean { members, p: power } => {
                let members = members
                    .iter()
                    .map(|child| (child.weight, here(&child.term)));
                mean(p, members, *power)
            }
            KernelF::Least { terms } => least(p, terms.iter().map(here)),
            KernelF::Offset { delta, term } => {
                let (x, has) = here(term);
                (offset(x, p.always(*delta)), has)
            }
            KernelF::OffsetBy { delta, term } => {
                let ((x, has), (delta, moves)) = (here(term), here(delta));
                (choose(moves, offset(x, delta), x), has)
            }
            KernelF::Gate { gate, body } => {
                let ((x, has), (gate, gated)) = (here(body), here(gate));
                let shut = 1.0 - gate;
                (choose(gated, choose(shut.above(x), shut, x), x), has)
            }
            KernelF::Importance { w, term } => {
                let (x, has) = here(term);
                (choose(x.above(0.0), x.power(p.always(*w)), 0.0), has)
            }
            KernelF::Shift { delta, term } => term.at(p, t + span(*delta), told),
            KernelF::Periodic {
                period,
                anchor,
                term,
            } => term.at(p, folded(t, span(*period), micros(*anchor)), told),
            KernelF::Piecewise(schedule) => {
                let knots = schedule.knots().iter();
                knots.fold(here(schedule.head()), |before, (from, piece)| {
                    pick(t.below(micros(*from)), before, here(piece))
                })
            }
            KernelF::Within {
                window,
                p: power,
                term,
            } => {
                let step = span(div_delta(*window, i64::from(SAMPLES)));
                mean(p, term.sampled(p, t, step, told).map(|x| (1.0, x)), *power)
            }
            KernelF::After {
                anchor,
                term,
                pending,
                ..
            } => {
                let moved = slid(term, anchor, done.0);
                let outcomes = candidates(p, t, (done, cancelled), moved, here(pending));
                least(p, outcomes.into_iter())
            }
            KernelF::Recur {
                anchor,
                term,
                pending,
                ..
            } => {
                let (last, is) = tended;
                let begun = choose(is, last.below(t + 1.0), false);
                pick(begun, slid(term, anchor, last), here(pending))
            }
        }
    }

    /// It at [`SAMPLES`] times after `t` and at `t`, so far apart.
    fn sampled<'p>(
        &self,
        p: Sheet<'p>,
        t: Wide<'p>,
        step: f64,
        told: Hears<'p>,
    ) -> impl Iterator<Item = Maybe<'p>> {
        let names = (("t", TOLD), ("out", "has"));
        let part =
            Circuit::<On<Truth, (f64, Told), (f64, bool)>>::new("part", names, |p, inputs| {
                self.at(p, inputs.0, inputs.1)
            });
        (0..=SAMPLES).map(move |n| p.call(&part, (t + f64::from(n) * step, told)))
    }
}

const SAMPLES: u8 = 64;

/// Whole microseconds from 1970.
#[expect(clippy::cast_precision_loss, reason = "exact up to the year 2255")]
pub fn micros(at: Instant) -> f64 {
    at.and_utc().timestamp_micros() as f64
}

#[expect(clippy::cast_precision_loss, reason = "exact up to 285 years")]
fn span(delta: Delta) -> f64 {
    us_of(delta) as f64
}

fn pick<'p>(when: Signal<'p, Truth, bool>, then: Maybe<'p>, otherwise: Maybe<'p>) -> Maybe<'p> {
    let ((x, has), (y, had)) = (then, otherwise);
    (choose(when, x, y), choose(when, has, had))
}

/// What an event says that was completed, and then says `moved`, that was cancelled, or that was neither. Until the time at
/// which it was, it says `pending`.
fn candidates<'p>(
    p: Sheet<'p>,
    t: Wide<'p>,
    (done, cancelled): (Maybe<'p>, Maybe<'p>),
    moved: Maybe<'p>,
    pending: Maybe<'p>,
) -> [Maybe<'p>; 3] {
    let read = |(at, is): Maybe<'p>, then| {
        let (x, has) = pick(at.above(t), pending, then);
        (x, choose(is, has, false))
    };
    let neither = choose(done.1, false, choose(cancelled.1, false, pending.1));
    [
        read(done, moved),
        read(cancelled, (p.always(1.0), p.always(true))),
        (pending.0, neither),
    ]
}

/// The lines between the landmarks, level before the first and after the last.
fn curve<'p>(p: Sheet<'p>, t: Wide<'p>, points: &[CurvePoint]) -> Wide<'p> {
    let last = p.always(points[points.len() - 1].value);
    let lines = points.windows(2).rev().fold(last, |later, pair| {
        let (from, to) = (micros(pair[0].at), micros(pair[1].at));
        let part = (t - from) / (to - from);
        let line = pair[0].value + (pair[1].value - pair[0].value) * part;
        choose(t.above(to), later, line)
    });
    choose(t.above(micros(points[0].at)), lines, points[0].value)
}

/// The time in the period from `anchor` on that says what `t` says.
fn folded(t: Wide<'_>, period: f64, anchor: f64) -> Wide<'_> {
    let since = t - anchor;
    let left = since - (since / period).floor() * period;
    // The quotient may have been rounded up to a whole number.
    anchor + choose(left.below(0.0), left + period, left)
}

fn offset<'p>(x: Wide<'p>, by: Wide<'p>) -> Wide<'p> {
    define("offset", (("x", "by"), "out"), (x, by), |_, (x, by)| {
        let up = by.above(0.0);
        x * (1.0 - choose(up, by, 0.0 - by)) + choose(up, by, 0.0)
    })
}

fn least<'p>(p: Sheet<'p>, members: impl Iterator<Item = Maybe<'p>>) -> Maybe<'p> {
    let none = (p.always(1.0), p.always(false));
    members.fold(none, |(least, had), (x, has)| {
        let lesser = choose(had, x.below(least), has);
        (
            choose(choose(has, lesser, false), x, least),
            choose(has, true, had),
        )
    })
}

/// The power mean of the members that have a value, each with its weight.
fn mean<'p>(
    p: Sheet<'p>,
    members: impl Iterator<Item = (f64, Maybe<'p>)>,
    power: f64,
) -> Maybe<'p> {
    let none = (p.always(0.0), p.always(0.0), p.always(false));
    let (sum, total, some) = members.fold(none, |(sum, total, some), (weight, (x, has))| {
        let x = choose(x.above(0.001), x, 0.001);
        let part = if power == 0.0 {
            x.ln()
        } else {
            x.power(p.always(power))
        };
        (
            sum + choose(has, weight * part, 0.0),
            total + choose(has, weight, 0.0),
            choose(has, true, some),
        )
    });
    let mean = sum / total;
    let mean = if power == 0.0 {
        mean.exp()
    } else {
        mean.power(p.always(1.0 / power))
    };
    (mean, some)
}
