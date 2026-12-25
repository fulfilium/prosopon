use std::cmp::Ordering;
use std::fmt;
use std::marker::PhantomData;

use prodrome_json::{FromJson, from_str};
use serde::{Serialize, Serializer};
use ts_rs::TS;
use viewtree::Answer;

use crate::answered::{UNREAD, answered};
use crate::slot::Slot;
use crate::sub::{Listens, Sub};

/// An `A` that waits for a `T`, which the page's script says. On the wire it is the `A`; its
/// TypeScript type holds the `T`, so the script that answers it with another type does not compile.
#[derive(TS)]
#[ts(
    bound = "A: TS, T: TS",
    type = "A & { readonly waits?: (told: T) => void }"
)]
pub struct Waits<A, T> {
    waiting: A,
    says: PhantomData<fn() -> T>,
}

impl<A, T> Waits<A, T> {
    const fn new(waiting: A) -> Self {
        Waits {
            waiting,
            says: PhantomData,
        }
    }

    /// The ask of an effect of the program's own. `case` is the case of the program's `Ask` that
    /// the answer comes back as, and it names the type of the answer: the effect takes no other.
    #[must_use]
    pub fn with<C>(case: impl FnOnce(Waits<C, T>) -> A, context: C) -> Self {
        Waits::new(case(Waits::new(context)))
    }

    /// The same wait of another ask: `map(identity)` is the identity, and `map(f).map(g)` is
    /// `map(g ∘ f)`.
    #[must_use]
    pub fn map<B>(self, f: impl FnOnce(A) -> B) -> Waits<B, T> {
        Waits::new(f(self.waiting))
    }
}

impl<A, T: FromJson> Waits<A, T> {
    /// What the script answered. An error is a script that failed or is of another version; a
    /// refusal that the program expects is a case of its `T`.
    pub fn answered(self, answer: Answer) -> (A, Result<T, String>) {
        (self.waiting, answered(answer))
    }

    /// One piece of news from a source of the program's own.
    pub fn heard(self, frame: &str) -> (A, Result<T, String>) {
        let told = from_str(frame).map_err(|e| format!("{UNREAD} ({e})"));
        (self.waiting, told)
    }
}

/// A source of the program's own: `from` names it to the page's script, which says a `T` each time
/// it has news. `case` is the case of the program's streams that the news comes back as.
#[must_use]
pub fn says<H, A, L, K, S, W, C, T>(
    case: impl FnOnce(Waits<C, T>) -> S,
    context: C,
    from: W,
) -> Listens<H, A, L, K, S, Waits<W, T>> {
    (
        Slot::Streamed(case(Waits::new(context))),
        Sub::Stream {
            from: Waits::new(from),
        },
    )
}

impl<A: Serialize, T> Serialize for Waits<A, T> {
    fn serialize<Z: Serializer>(&self, to: Z) -> Result<Z::Ok, Z::Error> {
        self.waiting.serialize(to)
    }
}

// A derive would ask of `T` what it asks of `A`, and no `T` is here.

impl<A: fmt::Debug, T> fmt::Debug for Waits<A, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Waits").field(&self.waiting).finish()
    }
}

impl<A: Clone, T> Clone for Waits<A, T> {
    fn clone(&self) -> Self {
        Waits::new(self.waiting.clone())
    }
}

impl<A: Copy, T> Copy for Waits<A, T> {}

impl<A: PartialEq, T> PartialEq for Waits<A, T> {
    fn eq(&self, other: &Self) -> bool {
        self.waiting == other.waiting
    }
}

impl<A: Eq, T> Eq for Waits<A, T> {}

impl<A: PartialOrd, T> PartialOrd for Waits<A, T> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        self.waiting.partial_cmp(&other.waiting)
    }
}

impl<A: Ord, T> Ord for Waits<A, T> {
    fn cmp(&self, other: &Self) -> Ordering {
        self.waiting.cmp(&other.waiting)
    }
}
