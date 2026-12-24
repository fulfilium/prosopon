//! The box's store of record. Each tab holds one, over the objects the device
//! keeps, so every tab of the device has the same box.

use prodrome::schema::headed::Event;
use prosopon::{Device, Thing};
use prosopon_store::office::Office;
use prosopon_store::shelf::Object;

use crate::book::{Book, Entry};
use crate::seeds::seeds;

/// A box that holds the invented recipes and what the device keeps.
pub fn open(kept: &[Thing]) -> Result<Office<Book>, String> {
    let mut office = Office::open("recipes", "office", 0, seeds())?;
    office.receive(objects(kept)?)?;
    Ok(office)
}

/// What to keep of a send, one thing for each object.
pub fn things(sent: &[Object]) -> Result<Vec<Thing>, String> {
    let thing = |object| serde_json::to_string(object).map(Thing::from);
    sent.iter()
        .map(|object| thing(object).map_err(|error| error.to_string()))
        .collect()
}

/// The objects that `things` made.
pub fn objects(kept: &[Thing]) -> Result<Vec<Object>, String> {
    let object = |thing: &Thing| serde_json::from_slice(thing.bytes());
    kept.iter()
        .map(|thing| object(thing).map_err(|error| error.to_string()))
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
        Device::Barred => "Nothing is kept on this device.",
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

    use prosopon_store::shelf::Shelf;
    use viewtree::replica::Store as _;
    use viewtree::state::Part as _;

    use super::{open, things};
    use crate::book::{Book, Change, Entry};
    use crate::seeds::seeds;

    /// The stored form of a write reads back as the write: every field, a time left out, and a removal.
    #[test]
    fn the_box_read_from_its_objects_is_the_writes_folded() -> Result<(), String> {
        let mut office = open(&[])?;
        let removal = Change {
            id: "porridge".to_owned(),
            entry: Entry::Remove,
        };
        let mut tab = Shelf::<Book>::new("ada", 0, office.frame(&[])?.objects)?;
        tab.seal(&removal, 1)?;
        let mut sent = Vec::new();
        for own in tab.own()? {
            sent.push(tab.object(&own.key)?);
        }
        office.send(&serde_json::json!({ "objects": sent, "readings": [] }).to_string())?;

        let mut written = BTreeMap::new();
        for change in seeds().iter().chain([&removal]) {
            Book::apply(&mut written, change);
        }
        let read = office.read::<Book>()?;
        assert_eq!(read, written);
        assert_eq!(read.len(), 2);
        assert_eq!(open(&things(&sent)?)?.read::<Book>()?, read);
        Ok(())
    }
}
