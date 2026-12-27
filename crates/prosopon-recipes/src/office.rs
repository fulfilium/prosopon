//! The box's store of record. Each tab holds one, over the texts the device
//! keeps, so every tab of the device has the same box.

use prodrome::event::Actor;
use prodrome::schema::headed::{Constructors, Event};
use prosopon::{Device, Thing};
use prosopon_store::office::Office;
use prosopon_store::proof::Writer;
use prosopon_store::run::Run;

use crate::book::{Book, Entry};
use crate::seeds::seeds;

/// A box that holds the invented recipes and what the device keeps.
pub fn open(run: Run, from: &Actor, kept: &[Thing]) -> Result<Office<Book>, String> {
    let mut office = Office::open(
        &Constructors::default(),
        Writer::session(run, "office", 0)?,
        "recipes",
        seeds(),
    )?;
    office.receive(from, texts(kept)?)?;
    Ok(office)
}

/// What to keep of a send, one thing for each text.
#[must_use]
pub fn things(texts: &[String]) -> Vec<Thing> {
    texts.iter().map(|text| Thing::from(text.clone())).collect()
}

/// The texts that `things` made.
pub fn texts(kept: &[Thing]) -> Result<Vec<String>, String> {
    let text = |thing: &Thing| String::from_utf8(thing.bytes().to_vec());
    kept.iter()
        .map(|thing| text(thing).map_err(|error| error.to_string()))
        .collect()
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

/// Refuses to remove a recipe.
#[must_use]
pub fn keeps(event: &Event<Entry>) -> Option<String> {
    match event.body() {
        Entry::Put(_) => None,
        Entry::Remove => Some("Only the owner of the box can remove a recipe.".to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use prodrome::schema::headed::Constructors;
    use prosopon_store::proof::{Session, Writer};
    use prosopon_store::run::Run;
    use prosopon_store::server::server;
    use prosopon_store::shelf::Shelf;
    use viewtree::replica::Store as _;
    use viewtree::state::Part as _;

    use super::{open, things};
    use crate::book::{Book, Change, Entry};
    use crate::seeds::seeds;

    /// The stored form of a write reads back as the write: every field, a time left out, and a removal.
    #[test]
    fn the_box_read_from_its_texts_is_the_writes_folded() -> Result<(), String> {
        let ada = Writer::session(Run::from([3; 32]), "ada", 0)?;
        let mut office = open(Run::from([1; 32]), &ada.actor, &[])?;
        let removal = Change {
            id: "porridge".to_owned(),
            entry: Entry::Remove,
        };
        let mut tab = Shelf::<Book, Session, _>::open(
            &Constructors::default(),
            ada.clone(),
            &office.frame(&[])?,
        )?;
        tab.seal(&removal, 1, &tab.heads()?)?;
        let sent = tab.letters()?[&server()].clone();
        let body = serde_json::json!({ "letter": sent, "readings": [] }).to_string();
        office.send(&ada.actor, &body)?;

        let mut written = BTreeMap::new();
        for change in seeds().iter().chain([&removal]) {
            Book::apply(&mut written, change);
        }
        let read = office.read::<Book>()?;
        assert_eq!(read, written);
        assert_eq!(read.len(), 2);
        assert_eq!(
            open(Run::from([2; 32]), &ada.actor, &things(&sent.0.prints))?.read::<Book>()?,
            read
        );
        Ok(())
    }
}
