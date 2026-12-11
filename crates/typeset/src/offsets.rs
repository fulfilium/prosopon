//! Byte offsets and UTF-16 offsets. Typst counts bytes of UTF-8; a browser's strings and a text area's selection count UTF-16
//! code units. They agree on ASCII and nowhere else (`é` is two bytes and one unit, an emoji four bytes and two units), so a
//! range that crosses to JavaScript unconverted lands in the wrong place at the first character that is not ASCII.

/// One text's character boundaries, in both units.
pub struct Offsets {
    /// `(byte, unit)` at the start of every character and then at the end of the text, increasing in both.
    marks: Vec<(usize, usize)>,
}

impl Offsets {
    pub fn of(text: &str) -> Offsets {
        let mut marks = Vec::with_capacity(text.len() + 1);
        let mut unit = 0;
        for (byte, c) in text.char_indices() {
            marks.push((byte, unit));
            unit += c.len_utf16();
        }
        marks.push((text.len(), unit));
        Offsets { marks }
    }

    /// The UTF-16 offset of a byte offset. A byte inside a character is that character's start; one past the end is the end.
    pub fn utf16(&self, byte: usize) -> usize {
        let after = self.marks.partition_point(|&(b, _)| b <= byte);
        self.marks[after - 1].1
    }

    /// The byte offset of a UTF-16 offset, rounded down the same way: a cursor between the two halves of a surrogate pair is
    /// before the pair.
    #[cfg(any(feature = "ide", test))]
    pub fn byte(&self, unit: usize) -> usize {
        let after = self.marks.partition_point(|&(_, u)| u <= unit);
        self.marks[after - 1].0
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::Offsets;

    proptest! {
        /// A byte offset's UTF-16 offset is the units of the text before it, rounded down to a character boundary.
        #[test]
        fn the_unit_offset_counts_the_characters_before_the_byte(text in "\\PC{0,24}", byte in 0usize..120) {
            let before: usize = text
                .char_indices()
                .take_while(|&(at, c)| at + c.len_utf8() <= byte)
                .map(|(_, c)| c.len_utf16())
                .sum();
            prop_assert_eq!(Offsets::of(&text).utf16(byte), before);
        }
    }

    proptest! {
        /// The two conversions are inverse at every character boundary.
        #[test]
        fn boundaries_round_trip(text in "\\PC{0,24}") {
            let offsets = Offsets::of(&text);
            for byte in text.char_indices().map(|(at, _)| at).chain([text.len()]) {
                prop_assert_eq!(offsets.byte(offsets.utf16(byte)), byte);
            }
        }
    }

    #[test]
    fn a_range_over_text_that_is_not_ascii_is_in_units() {
        // `é` is two bytes and one unit; the emoji is four bytes and two.
        let text = "é a😀b";
        let offsets = Offsets::of(text);
        let at = |needle: &str| text.find(needle).expect("in the text");
        assert_eq!((offsets.utf16(at("a")), offsets.utf16(at("b"))), (2, 5));
        assert_eq!(offsets.utf16(text.len()), 6);
        // Inside the emoji's bytes, and past the end.
        assert_eq!(offsets.utf16(at("😀") + 2), 3);
        assert_eq!(offsets.utf16(99), 6);
        // Between the emoji's two units is before it.
        assert_eq!(offsets.byte(4), at("😀"));
    }
}
