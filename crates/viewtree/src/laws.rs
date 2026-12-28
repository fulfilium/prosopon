//! The laws of `docs/one-machine.md` that hold for each part on its own, as functions a property test calls.

use crate::replica::{Since, Store, onward};
use crate::state::Part;

/// Law H for a part whose value is `f` over a store: `apply(e, f(S)) == f(S with e)`. `S with e` is `store` with
/// `event` sealed over everything it holds.
///
/// # Errors
/// The two sides differ, or the store cannot seal `event`, or `f` has no reading.
pub fn lens<S: Store, P: Part<Event = S::Event>>(
    store: &S,
    f: impl Fn(&S) -> Result<P::Value, String>,
    event: &S::Event,
) -> Result<(), String> {
    let mut applied = f(store)?;
    P::apply(&mut applied, event);
    let mut with = store.clone();
    with.seal(event, 0, &store.heads()?)?;
    let folded = f(&with)?;
    if applied == folded {
        Ok(())
    } else {
        Err(format!(
            "apply({event:?}) gives {applied:?}, f over the store with it gives {folded:?}"
        ))
    }
}

/// A value that a page got once stays the value: `f(was)`, moved on by the events that `now` has and `was` has not, is
/// `f(now)`. `now` holds everything that `was` holds. It answers how many events the value moved over. That is 0 where
/// the value has to be asked for again, and there the law says nothing: a test counts how often it is not 0.
///
/// # Errors
/// The two sides differ, or `f` has no reading.
pub fn moves_on<S: Store, P: Part<Event = S::Event>>(
    was: &S,
    now: &S,
    f: impl Fn(&S) -> Result<P::Value, String>,
) -> Result<usize, String> {
    let folded = f(now)?;
    let (old, new) = (was.heads()?, now.heads()?);
    match onward::<S, P>(now, &f(was)?, &old, &new)? {
        Some(moved) if moved != folded => Err(format!(
            "the value moves on to {moved:?}, f over the store gives {folded:?}"
        )),
        Some(_) => Ok(match now.since(&old, &new)? {
            Since::Over(events) | Since::Apart(events) => events.len(),
            Since::Unknown => 0,
        }),
        None => Ok(0),
    }
}
