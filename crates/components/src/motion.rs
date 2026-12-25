//! How long the page's movements and waits take, named once. The page reads them as the custom
//! properties `--m-answer`, `--m-leave`, `--m-enter` and `--m-toast` of `web/src/prosopon/tokens.css`, which
//! `look::tokens_css` writes from here.

/// What a duration is for, which decides what reduced motion does to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    /// A thing that moves. Under reduced motion it is 0, which `Settle::set` reads as rest.
    Movement,
    /// A thing that stays long enough to read or use. It is the same under reduced motion.
    Dwell,
}

/// One duration and the custom property that carries it to the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Token {
    /// The custom property, with its leading `--`.
    pub name: &'static str,
    pub ms: u32,
    pub kind: Kind,
}

impl Token {
    /// What the duration is under reduced motion, in ms.
    #[must_use]
    pub(crate) const fn reduced_ms(&self) -> u32 {
        match self.kind {
            Kind::Movement => 0,
            Kind::Dwell => self.ms,
        }
    }
}

/// How long a thing takes to answer the finger, in ms: a switch, a tick, a fold's arrow, a button let go. It is the beat
/// that the other movements are made from.
pub const ANSWER_MS: u32 = 120;

/// How long a thing takes to leave, in ms: a beat and a half.
pub const LEAVE_MS: u32 = longer(ANSWER_MS);

/// How long a thing takes to enter, in ms: half as long again as to leave.
pub const ENTER_MS: u32 = longer(LEAVE_MS);

const fn longer(ms: u32) -> u32 {
    ms * 3 / 2
}

/// How long a toast stays, in ms.
pub const TOAST_MS: u32 = 5000;

/// Every duration the page reads, in the order `tokens.css` lists them.
pub(crate) const ALL: [Token; 4] = [
    Token {
        name: "--m-answer",
        ms: ANSWER_MS,
        kind: Kind::Movement,
    },
    Token {
        name: "--m-leave",
        ms: LEAVE_MS,
        kind: Kind::Movement,
    },
    Token {
        name: "--m-enter",
        ms: ENTER_MS,
        kind: Kind::Movement,
    },
    Token {
        name: "--m-toast",
        ms: TOAST_MS,
        kind: Kind::Dwell,
    },
];
