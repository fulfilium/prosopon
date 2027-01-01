//! Which place of one signal each place of another belongs to.

use std::hash::{Hash, Hasher};
use std::ops::Range;
use std::sync::Arc;

/// A map from `MANY` places to `FEW` that keeps their order, as the number of places that each of the few has: which of 88
/// keys each partial belongs to. [`Signal::along`](crate::Signal::along) reads a signal along it, and
/// [`Signal::across`](crate::Signal::across) hears each run of places that belong to one.
///
/// ```
/// use circuits::{On, Spans, numbers::Circuit};
/// struct Sound;
/// impl clocked::Clock for Sound {}
///
/// let keys = Spans::<6, 3>::new("key", [3, 1, 2]).expect("three keys have six partials");
/// let level = Circuit::<On<Sound, [f32; 6], [f32; 6]>>::new("level", ("x", "out"), |_, x| {
///     x / x.sums(&keys).along(&keys)
/// });
/// assert_eq!(level.to_string(), "\
/// level(x[6]) -> out[6]
///   x2[n]  = sum n in key: x[n]
///   out[n] = x[n] / x2[key[n]]
///   key    = runs 3, 1, 2
/// ");
/// let mut sound = clocked::Runner::new(Sound);
/// let mut run = level.start();
/// assert_eq!(run.step(sound.tick(), [1.0, 2.0, 1.0, 5.0, 3.0, 1.0]), [0.25, 0.5, 0.25, 1.0, 0.75, 0.25]);
/// ```
#[derive(Clone, Debug)]
pub struct Spans<const MANY: usize, const FEW: usize>(pub(crate) Lengths);

impl<const MANY: usize, const FEW: usize> Spans<MANY, FEW> {
    /// The first of the few has the first `lengths[0]` places, and so on. `None` when the lengths do not add up to `MANY`.
    /// The text calls the map `name`, or by the name that it has for another map with the same runs. If something else has the
    /// name, a number follows it. A map to one place is not named: its sum is `sum n:`.
    #[must_use]
    pub fn new(name: &'static str, lengths: [usize; FEW]) -> Option<Self> {
        let ends = lengths.into_iter().scan(Some(0_usize), |end, length| {
            *end = end.and_then(|end| end.checked_add(length));
            Some(*end)
        });
        let ends: Arc<[usize]> = ends.collect::<Option<_>>()?;
        (ends.last().copied().unwrap_or(0) == MANY).then_some(Spans(Lengths { name, ends }))
    }
}

impl<const MANY: usize> Spans<MANY, 1> {
    /// All places belong to one.
    #[must_use]
    pub fn whole() -> Self {
        Spans(Lengths::whole(MANY))
    }
}

/// [`Spans`] without the two sizes in its type. In a definition that is used at many places, both of its signals have a
/// row for each copy, one after another, and the runs of a copy are these again. So no reading changes them for the copies.
#[derive(Clone, Debug)]
pub struct Lengths {
    pub name: &'static str,
    /// Where each run ends, and the next begins.
    pub ends: Arc<[usize]>,
}

impl Lengths {
    pub fn whole(places: usize) -> Self {
        Lengths {
            name: "all",
            ends: Arc::new([places]),
        }
    }

    /// Whether all places are one run.
    pub fn is_one(&self) -> bool {
        self.ends.len() == 1
    }

    /// Whether each place has a run of its own.
    pub fn are_single(&self) -> bool {
        self.lengths().all(|length| length == 1)
    }

    /// The length of all runs, when it is one.
    pub fn length(&self) -> Option<usize> {
        let mut lengths = self.lengths();
        let first = lengths.next()?;
        lengths.all(|length| length == first).then_some(first)
    }

    /// How many places all runs have together.
    pub fn places(&self) -> usize {
        self.ends.last().copied().unwrap_or(0)
    }

    /// The length of each run.
    pub fn lengths(&self) -> impl Iterator<Item = usize> + Clone {
        let starts = [0].into_iter().chain(self.ends.iter().copied());
        self.ends.iter().zip(starts).map(|(end, start)| end - start)
    }

    /// The places of the run `at`, counted over the runs of all copies.
    pub fn run(&self, at: usize) -> Range<usize> {
        let (copy, at) = (at / self.ends.len(), at % self.ends.len());
        let start = if at == 0 { 0 } else { self.ends[at - 1] };
        let copy = copy * self.places();
        copy + start..copy + self.ends[at]
    }

    /// The run that has the place `place`, counted over the places of all copies.
    pub fn owner(&self, place: usize) -> usize {
        let (copy, place) = (place / self.places(), place % self.places());
        copy * self.ends.len() + self.ends.partition_point(|end| *end <= place)
    }
}

/// Two are the same when their runs are, whatever they are called. So the text of a circuit has one name for the two, and two
/// definitions that differ in the name of a map alone are one.
impl PartialEq for Lengths {
    fn eq(&self, other: &Self) -> bool {
        self.ends == other.ends
    }
}

impl Eq for Lengths {}

impl Hash for Lengths {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.ends.hash(state);
    }
}
