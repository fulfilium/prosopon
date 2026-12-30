//! What an application's own programs read of a drawing: who can open what, and what closes a pane. `#[derive(FromJson)]`
//! refuses a generic type, so these are read here as it would read them.

use prodrome_json::{At, Claimed, FromJson, Refused, Unknown, View};

use crate::{App, Closes};

/// The members `names` of the object `at` holds, and nothing else of it.
fn record<'t, const N: usize>(
    at: At<'t>,
    names: &'static [&'static str; N],
) -> Result<[Option<At<'t>>; N], Refused> {
    let mut slots = [None; N];
    let whole = View::Whole(Claimed::Empty);
    at.object()?
        .slots(names, &mut slots, Unknown::Pass, whole)?;
    Ok(slots)
}

impl<L: FromJson> FromJson for App<L> {
    fn read(at: At<'_>) -> Result<Self, Refused> {
        let object = at.object()?;
        let [leaf, to, stands] = record(at, &["leaf", "to", "stands"])?;
        Ok(App {
            leaf: object.get(leaf, "leaf")?,
            to: object.get(to, "to")?,
            stands: object.get(stands, "stands")?,
        })
    }
}

impl<L: FromJson> FromJson for Closes<L> {
    fn read(at: At<'_>) -> Result<Self, Refused> {
        let object = at.object()?;
        let [app, to] = record(at, &["app", "to"])?;
        Ok(Closes {
            app: object.get(app, "app")?,
            to: object.get(to, "to")?,
        })
    }
}
