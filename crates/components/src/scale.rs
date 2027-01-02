//! Places on one scale from none to all, which is a [`Share`]: along a row ([`Places`]), and up a line over time
//! ([`Steps`]). In both a place is a box from the start of the scale to the share, which the CSS reads as `--p`.

use std::time::Duration;

use partnames::Attr::{AriaLabel, Class, Data, Role};
use partnames::kit::Reading;
use partnames::node::{El, el, text};
use partnames::{Node, Tag, view};

use crate::Share;
use crate::catalogue::Catalogued;

const PLACE: partnames::Attr = Data("prop-p");

/// A mark at a place on a scale, beside the bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sign {
    /// A line that the bar is held against.
    Against,
    /// A line that the caller says the bar falls short of: the bar is grey, and a reader hears it.
    Short,
    /// A circle where the bar stood before.
    Before,
}

impl Sign {
    /// The class, which is also the name that a mark keeps between two draws: a line keeps its own when the bar reaches it.
    fn class(self) -> (&'static str, &'static str) {
        match self {
            Sign::Against | Sign::Short => ("against", "place against"),
            Sign::Before => ("before", "place before"),
        }
    }

    /// What a reader hears of the mark. The bar's value stands beside it in words.
    fn said(self, at: Share) -> String {
        let percent = (at.get() * 100.0).round();
        match self {
            Sign::Against => format!("held against {percent}%"),
            Sign::Short => format!("short of {percent}%"),
            Sign::Before => format!("{percent}% before"),
        }
    }
}

/// A bar on a scale, and the marks over it. A share that is [`Reading::Loading`] leaves the scale empty for its bar; one
/// that is [`Reading::Error`] will not come, so with no mark there is no scale.
///
/// ```
/// use components::{Places, Share, Sign};
/// let at = Share::clamped;
/// let known = Places::from(at(0.62)).with(Sign::Short, at(0.8)).with(Sign::Before, at(0.5));
/// let running = Places::from(viewtree::kit::Reading::Loading).with(Sign::Before, at(0.5));
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct Places {
    bar: Reading<Share>,
    marks: Vec<(Sign, Share)>,
}

impl Places {
    /// `sign` too, over what is there. A mark that is not known adds nothing.
    #[must_use]
    pub fn with(mut self, sign: Sign, share: impl Into<Option<Share>>) -> Self {
        self.marks.extend(share.into().map(|share| (sign, share)));
        self
    }

    /// The scale, when something stands on it or still can. It is held for a bar that can come, so the bar moves nothing
    /// under it.
    pub(crate) fn draw<A>(&self) -> Option<Node<A>> {
        let bar = match &self.bar {
            Reading::Error { .. } if self.marks.is_empty() => return None,
            Reading::Loading | Reading::Error { .. } => None,
            Reading::Val { v } => Some(*v),
        };
        let said: Vec<String> = self.marks.iter().map(|(sign, at)| sign.said(*at)).collect();
        let scale = el(Tag::Div).set(Class, "scale");
        let scale = if said.is_empty() {
            scale
        } else {
            scale.set(Role, "img").set(AriaLabel, said.join(", "))
        };
        let class = if self.marks.iter().any(|(sign, _)| *sign == Sign::Short) {
            "place bar short"
        } else {
            "place bar"
        };
        let bar = bar.map(|at| ("bar".to_owned(), place(class, at).node()));
        let marks = self.marks.iter().enumerate().map(|(n, (sign, at))| {
            let (name, class) = sign.class();
            let same = self.marks[..n]
                .iter()
                .filter(|(other, _)| other.class().0 == name);
            (format!("{name}-{}", same.count()), place(class, *at).node())
        });
        Some(scale.named(bar.into_iter().chain(marks)).node())
    }
}

impl From<Reading<Share>> for Places {
    fn from(bar: Reading<Share>) -> Self {
        Self {
            bar,
            marks: Vec::new(),
        }
    }
}

impl From<Share> for Places {
    fn from(share: Share) -> Self {
        Self::from(Reading::Val { v: share })
    }
}

fn place<A>(class: &'static str, at: Share) -> El<A> {
    el(Tag::Div)
        .set(Class, class)
        .set(PLACE, at.get().to_string())
}

/// A share held for a time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Stretch {
    share: Share,
    held: Duration,
}

/// A share over time that is level between events: [`Steps::level`], and [`Steps::then`] what came after. It keeps every
/// event in its order, also two at one moment. Neighbours at one share are one stretch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Steps {
    before: Vec<Stretch>,
    last: Stretch,
}

impl Steps {
    /// `share`, held for a time that may be none.
    #[must_use]
    pub fn level(share: Share, held: Duration) -> Self {
        Self {
            before: Vec::new(),
            last: Stretch { share, held },
        }
    }

    /// This line, and `next` after its end.
    #[must_use]
    pub fn then(self, next: Self) -> Self {
        next.before
            .into_iter()
            .chain([next.last])
            .fold(self, Self::and)
    }

    fn and(mut self, next: Stretch) -> Self {
        if next.share == self.last.share {
            self.last.held = self.last.held.saturating_add(next.held);
        } else {
            self.before.push(std::mem::replace(&mut self.last, next));
        }
        self
    }
}

/// A line over time that steps. Each of `bands` is a name and the share where it begins, and the one where the line ends
/// stands out; names need a tenth of the scale each. `ends` are the value and the time at the start and at the end. A reader who does not see the line hears `said`.
///
/// ```
/// use components::{Share, Steps, steps};
/// use std::time::Duration;
/// let days = |n: u64| Duration::from_secs(n * 86_400);
/// let line = Steps::level(Share::clamped(0.3), days(4)).then(Steps::level(Share::clamped(0.7), days(9)));
/// let bands = [("unlikely", Share::EMPTY), ("likely", Share::clamped(0.5))];
/// let picture = steps::<()>(&line, bands, [("30%", "3 May"), ("70%", "16 May")], "It rose.");
/// ```
#[must_use]
pub fn steps<A>(
    line: &Steps,
    bands: impl IntoIterator<Item = (impl Into<String>, Share)>,
    ends: [(impl Into<String>, impl Into<String>); 2],
    said: impl Into<String>,
) -> Node<A> {
    let bands: Vec<(String, Share)> = bands
        .into_iter()
        .map(|(name, at)| (name.into(), at))
        .collect();
    let stretches = || line.before.iter().chain([&line.last]);
    let first = stretches().take(1);
    let course: Vec<_> = stretches()
        .zip(first.chain(stretches()))
        .map(|(now, before)| {
            el(Tag::Div)
                .set(Class, "stretch")
                .set(Data("prop-lasts"), now.held.as_millis().to_string())
                .set(Data("prop-from"), before.share.get().to_string())
                .set(PLACE, now.share.get().to_string())
                .node()
        })
        .collect();
    let reached = bands
        .iter()
        .map(|(_, at)| *at)
        .filter(|at| *at <= line.last.share)
        .max_by(|a, b| a.get().total_cmp(&b.get()));
    let bands: Vec<_> = bands
        .iter()
        .map(|(name, at)| {
            let class = if Some(*at) == reached {
                "band now"
            } else {
                "band"
            };
            place(class, *at).child(text(name.clone())).node()
        })
        .collect();
    let ends = Vec::from(ends.map(|(value, time)| {
        let (value, time): (String, String) = (value.into(), time.into());
        view! { Div "end" [view! { Div "end-value" [value] }, view! { Div [time] }] }
    }));
    el(Tag::Div)
        .set(Class, "steps")
        .set(Role, "img")
        .set(AriaLabel, said.into())
        .child(bands)
        .child(view! { Div "course" [course] })
        .child(view! { Div "ends" [ends] })
        .node()
}

#[must_use]
pub(crate) fn catalogue() -> Vec<Catalogued> {
    let at = Share::clamped;
    let bands = || {
        [
            ("almost never", 0.0),
            ("unlikely", 0.18),
            ("even", 0.4),
            ("likely", 0.6),
            ("almost surely", 0.82),
        ]
        .map(|(name, from)| (name, at(from)))
    };
    let hours = |n: u64| Duration::from_secs(n * 3600);
    let level = |share, held| Steps::level(at(share), hours(held));
    let quiet = level(0.5, 24 * 30);
    // Twenty events, the ninth and the tenth in one hour of one day.
    let moves = [
        (0.42, 30),
        (0.55, 52),
        (0.5, 20),
        (0.63, 75),
        (0.58, 41),
        (0.7, 18),
        (0.61, 60),
        (0.34, 1),
        (0.66, 1),
        (0.47, 90),
        (0.52, 33),
        (0.44, 47),
        (0.57, 26),
        (0.68, 80),
        (0.62, 15),
        (0.74, 64),
        (0.8, 38),
        (0.71, 22),
        (0.86, 70),
        (0.79, 12),
    ];
    let busy = moves
        .into_iter()
        .fold(level(0.3, 48), |line, (share, held)| {
            line.then(level(share, held))
        });
    crate::catalogue::states(
        "steps",
        [
            (
                "one event",
                steps(
                    &level(0.35, 24 * 9).then(level(0.72, 24 * 16)),
                    bands(),
                    [("35%", "3 May"), ("72%", "28 May")],
                    "It rose from 35% to 72% in one step.",
                ),
            ),
            (
                "twenty events, two of them in one hour",
                steps(
                    &busy,
                    bands(),
                    [("30%", "3 May"), ("79%", "10 June")],
                    "It rose from 30% to 79% in twenty steps.",
                ),
            ),
            (
                "no event",
                steps(
                    &quiet,
                    bands(),
                    [("50%", "3 May"), ("50%", "2 June")],
                    "It has stayed at 50%.",
                ),
            ),
        ],
    )
}
