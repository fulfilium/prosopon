use prodrome_json::{FromJson, FromMembers, Obj, Refused, View};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use viewtree::asks::{Answerable, Answerer, Kinded};

/// The `A` of a page that asks nothing once, and the `C` of an [`Input`](crate::Input) to a program with no
/// surroundings: there is no context to read, so one that arrives is refused.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, FromJson, TS,
)]
pub enum Never {}

impl FromMembers for Never {
    const CLAIMS: &'static [&'static str] = &[];

    fn read_in(_: Obj<'_>, _: View<'_>) -> Result<Self, Refused> {
        Err(Refused::message(&"this program has no surroundings"))
    }
}

impl Kinded for Never {
    fn kind(&self) -> &'static str {
        match *self {}
    }
}

impl Answerable for Never {
    fn answerer(&self) -> Option<Answerer> {
        match *self {}
    }
}

/// An application with no effects of its own has no asks in them to map.
impl<A, B> crate::effect::Asks<A, B> for Never {
    type Mapped = Never;

    fn map(self, _: &mut impl FnMut(A) -> B) -> Never {
        match self {}
    }
}
