//! The measurements behind `docs/design-circuits.md` that the clocked core does not carry: three audio circuits
//! composed as plain structs and by combinators against the same loop by hand, and Typst as a library (`bin/typeset`).

pub mod chain;
pub mod combinators;

/// The sound card's clock.
pub struct Audio;
impl clocked::Clock for Audio {}
impl clocked::Periodic for Audio {
    const RATE: u32 = 48_000;
}
