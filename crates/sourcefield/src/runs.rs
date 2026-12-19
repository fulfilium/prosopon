use crate::said::{Problem, Span};
use crate::wire::Run;

/// `source` cut at the edges of `shades` and of the places `marks` name, in order, the runs between the cuts partitioning
/// it. A cut inside a character moves to the character's start.
pub fn runs(source: &str, shades: &[Span], marks: &[Problem]) -> Vec<Run> {
    let units: Vec<u16> = source.encode_utf16().collect();
    let n = units.len();
    let at = |x: u32| (x as usize).min(n);
    let marked: Vec<(usize, usize)> = marks
        .iter()
        .filter_map(|m| {
            let place = m.place.as_ref()?;
            Some((
                at(place.from),
                at(place.to.max(place.from.saturating_add(1))),
            ))
        })
        .collect();
    let mut cuts: Vec<usize> = [0, n]
        .into_iter()
        .chain(shades.iter().flat_map(|s| [at(s.from), at(s.to)]))
        .chain(marked.iter().flat_map(|&(from, to)| [from, to]))
        .map(|c| {
            // The low half of a pair is no place to cut.
            if c > 0 && c < n && (0xDC00..0xE000).contains(&units[c]) {
                c - 1
            } else {
                c
            }
        })
        .collect();
    cuts.sort_unstable();
    cuts.dedup();
    cuts.windows(2)
        .map(|w| Run {
            text: String::from_utf16_lossy(&units[w[0]..w[1]]),
            tag: shades
                .iter()
                .find(|s| at(s.from) <= w[0] && w[0] < at(s.to))
                .map(|s| s.tag.clone()),
            marked: marked.iter().any(|&(from, to)| from <= w[0] && w[0] < to),
        })
        .collect()
}
