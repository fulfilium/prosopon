//! A divider's place in a person's words.

use tiles::Axis;

/// Where a divider stands, from the weights either side of its stop, left to right and top to
/// bottom; a right-to-left page is not handled.
pub(crate) fn told(axis: Axis, shares: Option<[u32; 2]>) -> String {
    let [a, b] = shares.unwrap_or([1, 1]);
    // Weights of 1 to 3 share no factor but when equal.
    let g = if a == b { a } else { 1 };
    let part = match (a / g, b / g) {
        (1, 3) => "a quarter".to_owned(),
        (1, 2) => "a third".to_owned(),
        (2, 3) => "two fifths".to_owned(),
        (1, 1) => "half".to_owned(),
        (3, 2) => "three fifths".to_owned(),
        (2, 1) => "two thirds".to_owned(),
        (3, 1) => "three quarters".to_owned(),
        _ => format!("{a} to {b}"),
    };
    let first = match axis {
        Axis::Across => "The left page",
        Axis::Down => "The upper page",
    };
    format!("{first} takes {part}")
}
