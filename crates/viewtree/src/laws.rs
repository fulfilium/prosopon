//! The laws of `docs/one-machine.md` that hold for each part on its own, as functions a property test calls.

use crate::replica::Store;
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
