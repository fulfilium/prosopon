//! What an application's own programs read of a drawing: where each open page stands. `#[derive(FromJson)]` refuses a
//! generic type, so it is read here as it would read it.

use prodrome_json::{At, Claimed, FromJson, Refused, Unknown, View};

use crate::Name;

impl<L: FromJson> FromJson for Name<L> {
    fn read(at: At<'_>) -> Result<Self, Refused> {
        let object = at.object()?;
        let mut slots = [None; 3];
        let whole = View::Whole(Claimed::Empty);
        object.slots(&["page", "leaf", "at"], &mut slots, Unknown::Pass, whole)?;
        let [page, leaf, stands] = slots;
        Ok(Name {
            page: object.get(page, "page")?,
            leaf: object.get(leaf, "leaf")?,
            at: object.get(stands, "at")?,
        })
    }
}
