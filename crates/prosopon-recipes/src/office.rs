//! The box's store of record. Each tab has one, which holds nothing but the seeds when it opens. It gets the person's
//! writes from the page, as any server gets back what it lost.

use prodrome::schema::headed::{Constructors, Event};
use prosopon::Device;
use prosopon_store::office::Office;
use prosopon_store::proof::Writer;
use prosopon_store::run::Run;

use crate::book::{Book, Entry};
use crate::seeds::seeds;

/// A box that holds the invented recipes.
pub fn open(run: Run) -> Result<Office<Book>, String> {
    let writer = Writer::session(run, "office", 0)?;
    Office::open(&Constructors::default(), writer, "recipes", seeds())
}

/// What the person is told of how the device keeps the box.
#[must_use]
pub fn standing(device: &Device) -> &'static str {
    match device {
        Device::Lasting { .. } => "Kept on this device.",
        Device::Clearable { .. } => {
            "Kept on this device. The browser may clear it when space runs low."
        }
        Device::Barred => "This page cannot keep anything on this device.",
    }
}

/// Refuses each write of the person.
#[must_use]
pub fn keeps(_: &Event<Entry>) -> Option<String> {
    Some("Only the owner of the box can change it.".to_owned())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use prodrome::schema::headed::Constructors;
    use prosopon::Device;
    use prosopon_store::proof::{Session, Writer};
    use prosopon_store::run::Run;
    use prosopon_store::server::server;
    use prosopon_store::shelf::Shelf;
    use viewtree::replica::{Over, Store as _};
    use viewtree::state::Part as _;

    use super::open;
    use crate::book::{Book, Change, Entry};
    use crate::seeds::seeds;

    /// The stored form of a write reads back as the write: every field, a time left out, and a removal.
    #[test]
    fn the_box_read_from_its_texts_is_the_writes_folded() -> Result<(), String> {
        let ada = Writer::session(Run::from([3; 32]), "ada", 0)?;
        let mut office = open(Run::from([1; 32]))?;
        let removal = Change {
            id: "porridge".to_owned(),
            entry: Entry::Remove,
        };
        let mut tab = Shelf::<Book, Session, _>::open(
            &Constructors::default(),
            ada.clone(),
            &office.frame(&viewtree::replica::Needs::everything())?,
            &Device::Barred,
        )?;
        tab.seal(&removal, 1, Over::Screen(&tab.heads()?))?;
        let sent = tab.letters()?[&server()].clone();
        let body =
            serde_json::json!({ "letter": sent, "needs": viewtree::replica::Needs::everything() })
                .to_string();
        office.send(&ada.actor, &body)?;

        let mut written = BTreeMap::new();
        for change in seeds().iter().chain([&removal]) {
            Book::apply(&mut written, change);
        }
        let read = office.read::<Book>()?;
        assert_eq!(read, written);
        assert_eq!(read.len(), 2);
        Ok(())
    }
}
