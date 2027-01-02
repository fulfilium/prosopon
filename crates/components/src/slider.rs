//! A number that a person moves between two ends: see `slider`.

use std::num::NonZeroU32;

use partnames::Attr::{AriaLabel, AriaValuetext, Class, Max, Min, Step, Type, Value};
use partnames::node::{Handler, el};
use partnames::{Listener, Node, Slid, Tag};

use crate::catalogue::Catalogued;
use crate::senses::seen_only;

/// The numbers of a slider.
///
/// Two ends, and between them each number that is a whole number of steps from the lower one. A page that counts in parts says so in its unit, as 40 hundredths for 0.4.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Track {
    low: i32,
    step: NonZeroU32,
    /// How many steps the upper end is from the lower one.
    steps: NonZeroU32,
}

impl Track {
    /// None unless the steps fit.
    ///
    /// A whole number of them, one or more, goes from `low` up to `high`. In a `const` the compiler asks.
    #[must_use]
    pub const fn of(low: i32, high: i32, step: u32) -> Option<Track> {
        let Some(step) = NonZeroU32::new(step) else {
            return None;
        };
        let long = low.abs_diff(high);
        match NonZeroU32::new(long / step.get()) {
            Some(steps) if low < high && long.is_multiple_of(step.get()) => {
                Some(Track { low, step, steps })
            }
            Some(_) | None => None,
        }
    }

    /// The number of the track that is the nearest to `n`, the upper one of two.
    fn nearest(self, n: i32) -> i32 {
        let long = n.max(self.low).abs_diff(self.low);
        let under = (long / self.step).min(self.steps.get());
        let up = long % self.step >= self.step.get().div_ceil(2);
        self.at((under + u32::from(up)).min(self.steps.get()))
    }

    /// The number `steps` above the lower end.
    fn at(self, steps: u32) -> i32 {
        self.low.wrapping_add_unsigned(steps * self.step.get())
    }
}

/// A number that a person moves.
///
/// It lies between two ends. The page holds `at`, and `words` say it with its unit, to the eye and to a screen reader. `act` hears each number as the
/// finger shows it, so a page can follow it at once, and the last one again when the finger lets go, which is the time to
/// write it down. A page that treats both alike asks for [`Slid::at`]. Each number that `act` hears is on the track. The
/// keys are the browser's: an arrow is a step, Page Up and Page Down go further, Home and End go to the ends.
///
/// ```
/// use components::{Track, slider};
/// let view = slider("Loud", Track::of(0, 100, 5).unwrap(), 40, "40%", viewtree::Slid::at);
/// ```
#[must_use]
pub fn slider<A: 'static>(
    name: &str,
    track: Track,
    at: i32,
    words: &str,
    act: impl Fn(Slid) -> A + 'static,
) -> Node<A> {
    let hear = Handler::new(track, |track, slid: Slid| slid.map(|n| track.nearest(n)));
    el(Tag::Div)
        .set(Class, "slider")
        .child(seen_only(el(Tag::Span).child(name)))
        .child(seen_only(el(Tag::Span).child(words)))
        .child(
            el(Tag::Input)
                .set(Class, "tap slide")
                .set(Type, "range")
                // Before the value, which the browser holds to them.
                .set(Min, track.low.to_string())
                .set(Max, track.at(track.steps.get()).to_string())
                .set(Step, track.step.to_string())
                .set(Value, track.nearest(at).to_string())
                .set(AriaLabel, name)
                .set(AriaValuetext, words)
                .on(Listener::Slide(hear.map(act)))
                .node(),
        )
        .node()
}

#[must_use]
pub(crate) fn catalogue() -> Vec<Catalogued> {
    const LOUD: Track = Track::of(0, 100, 5).unwrap();
    let drawn = |at: i32| slider("Loudness", LOUD, at, &format!("{at}%"), |_| ());
    crate::catalogue::states(
        "slider",
        [
            ("at its lower end", drawn(0)),
            ("between its ends", drawn(40)),
            ("at its upper end", drawn(100)),
        ],
    )
}
