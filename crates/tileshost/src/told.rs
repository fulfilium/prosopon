//! A line's place in a person's words.

use tiles::{Axis, Drawn, Px, Side};

/// Where the line is drawn, as a part of the whole width or height: its name where it stands on one a person can name,
/// else a percentage; or the edge it is at. Left to right and top to bottom; a right-to-left page is not handled.
pub(crate) fn told(axis: Axis, drawn: Drawn, at: Px, whole: Px) -> String {
    let edge = |edge| format!("At the {edge}: what is behind it is out of sight");
    match (drawn, axis) {
        (Drawn::Waits(Side::First), Axis::Across) => edge("left"),
        (Drawn::Waits(Side::First), Axis::Down) => edge("top"),
        (Drawn::Waits(Side::Second), Axis::Across) => edge("right"),
        (Drawn::Waits(Side::Second), Axis::Down) => edge("bottom"),
        (Drawn::Between, Axis::Across) => format!("At {} of the width", part(at, whole)),
        (Drawn::Between, Axis::Down) => format!("At {} of the height", part(at, whole)),
    }
}

fn part(at: Px, whole: Px) -> String {
    let (at, whole) = (u64::from(at.0), u64::from(whole.0.max(1)));
    let near = |part: u64, of: u64| (whole * part + of / 2) / of == at;
    [
        (1, 4, "a quarter"),
        (1, 3, "a third"),
        (1, 2, "half"),
        (2, 3, "two thirds"),
        (3, 4, "three quarters"),
    ]
    .into_iter()
    .find(|&(part, of, _)| near(part, of))
    .map_or_else(
        || format!("{}%", (at * 100 + whole / 2) / whole),
        |(_, _, name)| name.to_owned(),
    )
}
