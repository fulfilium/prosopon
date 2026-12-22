//! The box's store of record. The page holds it, so two tabs do not share it
//! and a reload starts it again.

use prodrome::schema::headed::Event;
use prosopon_store::office::Office;

use crate::book::{Book, Entry};
use crate::seeds::seeds;

/// A box that holds the invented recipes.
pub fn open() -> Result<Office<Book>, String> {
    Office::open("recipes", "office", 0, seeds())
}

/// Refuses to remove a recipe.
#[must_use]
pub fn keeps(event: &Event<Entry>) -> Option<String> {
    match event.body() {
        Entry::Put(_) => None,
        Entry::Remove => Some("Only the owner of the box can remove a recipe.".to_owned()),
    }
}

/// The flags a tab starts from: its name, its epoch and the objects held.
pub fn flags(office: &Office<Book>, actor: &str, epoch: u64) -> Result<String, String> {
    serde_json::to_string(&(actor, epoch, office.frame(&[])?.objects))
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use prosopon_store::shelf::Shelf;
    use viewtree::replica::Store as _;
    use viewtree::state::Part as _;

    use super::open;
    use crate::book::{Book, Change, Entry};
    use crate::seeds::seeds;

    /// The stored form of a write reads back as the write: every field, a time left out, and a removal.
    #[test]
    fn the_box_read_from_its_objects_is_the_writes_folded() -> Result<(), String> {
        let mut office = open()?;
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
        Ok(())
    }
}
