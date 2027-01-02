//! A slider's knob under a person's finger or keys.

/// Where a person put the knob. A finger says `Moves` at each new number, and `Rests` as it lets go on another number than
/// it found. A key says both at once. A finger that scrolls the page after all says both with the number it found.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Slid {
    Moves(i32),
    Rests(i32),
}

impl Slid {
    /// The number under the knob.
    #[must_use]
    pub fn at(self) -> i32 {
        match self {
            Slid::Moves(at) | Slid::Rests(at) => at,
        }
    }

    /// The same, at `f` of its number.
    #[must_use]
    pub fn map(self, f: impl FnOnce(i32) -> i32) -> Slid {
        match self {
            Slid::Moves(at) => Slid::Moves(f(at)),
            Slid::Rests(at) => Slid::Rests(f(at)),
        }
    }

    #[must_use]
    pub fn print(self) -> String {
        match self {
            Slid::Moves(at) => format!("Moves\0{at}"),
            Slid::Rests(at) => format!("Rests\0{at}"),
        }
    }

    #[must_use]
    pub fn read(words: &str) -> Option<Slid> {
        let (does, at) = words.split_once('\0')?;
        let at = at.parse().ok()?;
        match does {
            "Moves" => Some(Slid::Moves(at)),
            "Rests" => Some(Slid::Rests(at)),
            _ => None,
        }
    }
}
