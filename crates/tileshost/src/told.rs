//! A line's place in a person's words.

use tiles::{Axis, Px};

/// Where the line is drawn, as a part of the whole width or height: its name where it stands on one
/// a person can name, else a percentage. Left to right and top to bottom; a right-to-left page is
/// not handled.
pub(crate) fn told(axis: Axis, at: Px, whole: Px) -> String {
    let whole = whole.0.max(1);
    let near = |part: u32, of: u32| (whole * part + of / 2) / of == at.0;
    let part = [
        (1, 4, "a quarter"),
        (1, 3, "a third"),
        (1, 2, "half"),
        (2, 3, "two thirds"),
        (3, 4, "three quarters"),
    ]
    .into_iter()
    .find(|&(part, of, _)| near(part, of))
    .map_or_else(
        || format!("{}%", (at.0 * 100 + whole / 2) / whole),
        |(_, _, name)| name.to_owned(),
    );
    match axis {
        Axis::Across => format!("At {part} of the width"),
        Axis::Down => format!("At {part} of the height"),
    }
}
