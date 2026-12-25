//! A note of an event, read as runs of words and links.

use url::Url;

/// A stretch of a note. The runs of a note, one after another, are the note as written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Run {
    Words(String),
    /// An address a page may link: it is its own words, so a link says where it goes.
    Link(String),
}

impl Run {
    #[must_use]
    pub fn text(&self) -> &str {
        match self {
            Run::Words(text) | Run::Link(text) => text,
        }
    }
}

/// The runs of `note`, none for an empty one. A link is an `http` or `https` address in ASCII with a host and no user
/// before it. Anything else, `javascript:` included, stays words.
#[must_use]
pub fn runs(note: &str) -> Vec<Run> {
    let mut runs = Vec::new();
    let mut taken = 0;
    for (start, _) in note.match_indices("http") {
        if start < taken {
            continue;
        }
        if let Some(address) = address_at(note, start) {
            if start > taken {
                runs.push(Run::Words(note[taken..start].to_owned()));
            }
            runs.push(Run::Link(address.to_owned()));
            taken = start + address.len();
        }
    }
    if taken < note.len() {
        runs.push(Run::Words(note[taken..].to_owned()));
    }
    runs
}

fn address_at(note: &str, start: usize) -> Option<&str> {
    let rest = &note[start..];
    let inside_a_word = note[..start].ends_with(|c: char| c.is_ascii_alphanumeric());
    if inside_a_word || !(rest.starts_with("https://") || rest.starts_with("http://")) {
        return None;
    }
    let end = rest
        .find(|c: char| !c.is_ascii_graphic() || "<>\"`{}|\\^".contains(c))
        .unwrap_or(rest.len());
    // A letter of another script right after means the address goes on, and half of it is another place.
    if rest[end..].starts_with(|c: char| !c.is_ascii() && c.is_alphanumeric()) {
        return None;
    }
    let address = without_punctuation(&rest[..end]);
    let url = Url::parse(address).ok()?;
    (url.host().is_some() && url.username().is_empty() && url.password().is_none())
        .then_some(address)
}

/// `address` without the punctuation of the sentence around it. A closing bracket stays when the address opened it.
fn without_punctuation(mut address: &str) -> &str {
    let unopened = |address: &str, open, close| {
        address.ends_with(close) && address.matches(close).count() > address.matches(open).count()
    };
    while address.ends_with(['.', ',', ';', ':', '!', '?', '\''])
        || unopened(address, '(', ')')
        || unopened(address, '[', ']')
    {
        address = &address[..address.len() - 1];
    }
    address
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::{Run, runs};

    fn links(note: &str) -> Vec<String> {
        runs(note)
            .into_iter()
            .filter_map(|run| match run {
                Run::Link(to) => Some(to),
                Run::Words(_) => None,
            })
            .collect()
    }

    #[test]
    fn the_address_of_a_sentence_ends_before_its_punctuation() {
        for (note, link) in [
            (
                "Merged: https://example.test/pull/12.",
                "https://example.test/pull/12",
            ),
            ("(see http://example.test/a)", "http://example.test/a"),
            (
                "https://example.test/A_(b), then",
                "https://example.test/A_(b)",
            ),
            ("见https://example.test/x。", "https://example.test/x"),
            (
                "<a href=\"https://example.test/\">",
                "https://example.test/",
            ),
        ] {
            assert_eq!(links(note), [link], "{note}");
        }
    }

    #[test]
    fn what_could_mislead_stays_words() {
        for note in [
            "javascript:alert(1)",
            "data:text/html,x",
            "https://",
            "https://example.test@elsewhere.test/",
            "https://example.test/caf\u{e9}",
            "https://ex\u{430}mple.test/",
            "xhttps://example.test/",
        ] {
            assert_eq!(links(note), Vec::<String>::new(), "{note}");
        }
    }

    proptest! {
        #[test]
        fn the_runs_say_the_note_and_every_link_is_an_address(
            note in "((https?://|javascript:|http)?[a-z0-9./()@?:, \n<\"é\u{202e}-]{0,12}){0,6}",
        ) {
            let runs = runs(&note);
            prop_assert_eq!(runs.iter().map(Run::text).collect::<String>(), note);
            for run in &runs {
                prop_assert!(!run.text().is_empty());
                if let Run::Link(to) = run {
                    prop_assert!(to.starts_with("http://") || to.starts_with("https://"));
                    prop_assert!(to.is_ascii());
                }
            }
        }
    }
}
