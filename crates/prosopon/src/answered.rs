use prodrome_json::FromJson;
use viewtree::Answer;
use viewtree::kit::Reading;

pub const UNREAD: &str = "the box answered in a shape this page does not read";

/// # Errors
/// The box refused it, did not answer, or answered in another shape.
pub fn answered<T: FromJson>(a: Answer) -> Result<T, String> {
    parsed(a.body()?.bytes())
}

pub(crate) fn parsed<T: FromJson>(text: &[u8]) -> Result<T, String> {
    prodrome_json::from_slice(text).map_err(|e| format!("{UNREAD} ({e})"))
}

/// A refusal, or an answer of another shape, is an error in its words.
#[must_use]
pub fn read<T: FromJson>(r: Reading<Answer>) -> Reading<T> {
    match r {
        Reading::Loading => Reading::Loading,
        Reading::Error { e } => Reading::Error { e },
        Reading::Val { v } => match answered(v) {
            Ok(v) => Reading::Val { v },
            Err(e) => Reading::Error { e },
        },
    }
}
