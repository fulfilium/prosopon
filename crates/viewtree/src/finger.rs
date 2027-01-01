//! A finger on a region of the page, from its landing to its end.

use crate::node::Moment;

/// What a finger does. Of one finger a region hears `Landed`, then `Moved` any number of times, then `Lifted` or `Lost`
/// once, and nothing after that.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Phase {
    Landed,
    Moved,
    Lifted,
    /// The browser took it, as a scroll does, the region left the page, or the window lost the focus.
    Lost,
}

impl Phase {
    const ALL: [Phase; 4] = [Phase::Landed, Phase::Moved, Phase::Lifted, Phase::Lost];

    const fn word(self) -> &'static str {
        match self {
            Phase::Landed => "Landed",
            Phase::Moved => "Moved",
            Phase::Lifted => "Lifted",
            Phase::Lost => "Lost",
        }
    }
}

/// A finger at a moment, as a region that gives its fingers hears it. A mouse is a finger by its main button.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Finger {
    /// No two fingers have one.
    pub id: u32,
    pub phase: Phase,
    /// CSS pixels right of and below the corner that the region's box had as the finger landed; outside the box where the
    /// finger slid off it.
    pub x: i32,
    pub y: i32,
    /// The region's box as the finger landed.
    pub wide: i32,
    pub high: i32,
    pub moment: Moment,
}

impl Finger {
    #[must_use]
    pub fn print(&self) -> String {
        let Finger {
            id,
            phase,
            x,
            y,
            wide,
            high,
            moment,
        } = self;
        [
            id.to_string(),
            phase.word().to_owned(),
            x.to_string(),
            y.to_string(),
            wide.to_string(),
            high.to_string(),
            moment.print(),
        ]
        .join("\0")
    }

    #[must_use]
    pub fn read(words: &str) -> Option<Finger> {
        let mut parts = words.split('\0');
        let mut next = || parts.next();
        let finger = Finger {
            id: next()?.parse().ok()?,
            phase: {
                let word = next()?;
                Phase::ALL.into_iter().find(|p| p.word() == word)?
            },
            x: next()?.parse().ok()?,
            y: next()?.parse().ok()?,
            wide: next()?.parse().ok()?,
            high: next()?.parse().ok()?,
            moment: Moment::read(next()?)?,
        };
        next().is_none().then_some(finger)
    }
}
