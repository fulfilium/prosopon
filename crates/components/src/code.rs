//! A text as a code that a camera reads: see `code`.

use std::fmt::Write as _;

use partnames::Attr::{AriaLabel, Class, Data, Role};
use partnames::node::el;
use partnames::{Node, Tag};
use qrcodegen::{QrCode, QrCodeEcc};

use crate::catalogue::Catalogued;

/// The empty edge around a code, in modules, which a camera needs to find it.
const EDGE: i32 = 4;

/// A text that a code can hold, as its modules. Making one reads the text once.
///
/// ```
/// use components::Code;
/// assert!(Code::of("https://example.test/").is_ok());
/// # assert!(Code::of(&"a".repeat(3_000)).is_err());
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Code {
    /// The side in modules, the edge included, a space, and the SVG path of the dark modules.
    drawn: String,
}

/// The text is longer than a code holds: 2,331 bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TooLong;

impl Code {
    pub fn of(text: &str) -> Result<Code, TooLong> {
        let code = QrCode::encode_text(text, QrCodeEcc::Medium).map_err(|_| TooLong)?;
        let size = code.size();
        let mut drawn = format!("{} ", size + 2 * EDGE);
        for y in 0..size {
            let mut x = 0;
            while x < size {
                // A module outside the square is light, so a run ends at the edge.
                let mut run = 0;
                while code.get_module(x + run, y) {
                    run += 1;
                }
                if run > 0 {
                    // Writing into a `String` does not fail.
                    let _ = write!(drawn, "M{} {}h{run}v1h-{run}z", x + EDGE, y + EDGE);
                }
                x += run.max(1);
            }
        }
        Ok(Code { drawn })
    }
}

/// A [`Code`] for a camera. It is a picture, dark on white in both themes, with `words` for a person who sees no picture.
/// The browser draws it; a page drawn without one shows an empty white square.
///
/// ```
/// use components::{Code, TooLong, code};
/// let invite = Code::of("https://example.test/#join")?;
/// let picture = code::<()>(&invite, "The invite, as a code for a camera");
/// # Ok::<(), TooLong>(())
/// ```
#[must_use]
pub fn code<A: Clone + 'static>(code: &Code, words: &str) -> Node<A> {
    el(Tag::Div)
        .set(Class, "camera-code")
        .set(Role, "img")
        .set(AriaLabel, words)
        .set(Data("code"), code.drawn.clone())
        .node()
}

#[must_use]
pub(crate) fn catalogue() -> Vec<Catalogued> {
    let of = |text: &str| Code::of(text).map(|c| code(&c, "A code for a camera"));
    let states = [
        ("a link", of("https://example.test/#join")),
        (
            "a long link",
            of(&format!(
                "https://example.test/#join.{}",
                "0123456789abcdef".repeat(8)
            )),
        ),
    ];
    crate::catalogue::states(
        "code",
        states.into_iter().filter_map(|(n, c)| Some((n, c.ok()?))),
    )
}
