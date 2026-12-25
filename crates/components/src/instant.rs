//! An instant, written for the reader by their own browser: see `instant`.

use partnames::Attr::{Class, Data};
use partnames::node::el;
use partnames::{Moment, Node, Tag};

use crate::catalogue::Catalogued;

/// An instant on a page. The view holds only the [`Moment`]; the browser writes it in its own zone and language, right
/// across a change of the clocks, so no program needs the reader's zone. A page drawn without a browser shows nothing.
///
/// ```
/// use components::instant;
/// use viewtree::Moment;
/// let said = instant::<()>(Moment(1_798_110_240_000));
/// ```
#[must_use]
pub fn instant<A: Clone + 'static>(moment: Moment) -> Node<A> {
    el(Tag::Time)
        .set(Class, "instant")
        .set(Data("instant"), moment.print())
        .node()
}

/// An instant of a past year, which says its year: a picture of this one would change at the new year.
#[must_use]
pub(crate) fn catalogue() -> Vec<Catalogued> {
    crate::catalogue::states(
        "instant",
        [("a past year", instant(Moment(1_737_399_840_000)))],
    )
}
