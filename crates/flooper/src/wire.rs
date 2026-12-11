//! The roots of the program's clocks, joined by their buffers.

use clocked::{Latest, Periodic, Queue, Read, Write, latest, queue};

use crate::clocks::{Capture, Frame};
use crate::log::Press;
use crate::sound::{Ends, MIC, PRESSES, Seen, Sound};
use crate::writer::Writer;

/// What each thread takes: the audio clock's looper, the writer, and the ends the window and the microphone's
/// callback hold.
pub struct Wired<C: Periodic> {
    pub sound: Sound<C>,
    pub writer: Writer,
    pub mic: Write<Capture, Queue<f32, MIC>>,
    pub presses: Write<Frame, Queue<Press, PRESSES>>,
    pub shown: Read<Frame, Latest<Seen>>,
}

#[must_use]
pub fn wired<C: Periodic>() -> Wired<C> {
    let (presses_in, presses) = queue();
    let (mic_in, mic) = queue();
    let (spares_in, spares) = queue();
    let (told, told_out) = queue();
    let (shown, shown_out) = latest(Seen::REST);
    Wired {
        sound: Sound::new(Ends {
            presses,
            mic,
            spares,
            told,
            shown,
        }),
        writer: Writer::new(told_out, spares_in),
        mic: mic_in,
        presses: presses_in,
        shown: shown_out,
    }
}
