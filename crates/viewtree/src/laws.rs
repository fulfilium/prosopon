//! The laws of `docs/one-machine.md` that hold for each part on its own, as functions a property test calls.

use crate::replica::{Store, onward};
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
/// `f(now)`. `now` holds everything that `was` holds. Where two writers wrote apart about one thing and `P` keeps both,
/// the value is asked for again and the law says nothing.
///
/// # Errors
/// The two sides differ, or `f` has no reading.
pub fn moves_on<S: Store, P: Part<Event = S::Event>>(
    was: &S,
    now: &S,
    f: impl Fn(&S) -> Result<P::Value, String>,
) -> Result<(), String> {
    let folded = f(now)?;
    match onward::<S, P>(now, &f(was)?, &was.heads()?, &now.heads()?)? {
        Some(moved) if moved != folded => Err(format!(
            "the value moves on to {moved:?}, f over the store gives {folded:?}"
        )),
        Some(_) | None => Ok(()),
    }
}
