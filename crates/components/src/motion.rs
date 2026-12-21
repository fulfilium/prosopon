//! How long the page's movements and waits take, named once. The page reads them as the custom
//! properties `--m-quick`, `--m-sheet` and `--m-toast` of `web/src/prosopon/tokens.css`, which
//! `tests/contract.rs` writes from here.

/// What a duration is for, which decides what reduced motion does to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A thing that moves. Under reduced motion it is 0, which `Settle::set` reads as rest.
    Movement,
    /// A thing that stays long enough to read or use. It is the same under reduced motion.
    Dwell,
}

/// One duration and the custom property that carries it to the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Token {
    /// The custom property, with its leading `--`.
    pub name: &'static str,
    pub ms: u32,
    pub kind: Kind,
}

impl Token {
    /// What the duration is under reduced motion, in ms.
    #[must_use]
    pub const fn reduced_ms(&self) -> u32 {
        match self.kind {
            Kind::Movement => 0,
            Kind::Dwell => self.ms,
        }
    }
}

/// How long a press, a fold and a switch take to turn, in ms.
pub const QUICK_MS: u32 = 120;

/// How long a sheet takes to go between shut and open, in ms, for the page's `Settle`.
pub const SHEET_MS: u32 = 280;

/// How long a toast stays, in ms.
pub const TOAST_MS: u32 = 5000;

/// Every duration the page reads, in the order `tokens.css` lists them.
pub const ALL: [Token; 3] = [
    Token {
        name: "--m-quick",
        ms: QUICK_MS,
        kind: Kind::Movement,
    },
    Token {
        name: "--m-sheet",
        ms: SHEET_MS,
        kind: Kind::Movement,
    },
    Token {
        name: "--m-toast",
        ms: TOAST_MS,
        kind: Kind::Dwell,
    },
];
