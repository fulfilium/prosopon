//! The box's store of record. The page holds it, so two tabs do not share it
//! and a reload starts it again.

use std::collections::BTreeMap;

use prosopon_store::shelf::{Object, Shelf, Stored, genesis};
use viewtree::replica::Store as _;

use crate::book::Book;
use crate::seeds::seeds;

#[derive(serde::Deserialize)]
struct Sent {
    objects: Vec<Object>,
}

pub struct Office(BTreeMap<String, Object>);

fn shelf(objects: Vec<Object>) -> Result<Shelf<Book>, String> {
    Shelf::new("office", 0, objects)
}

impl Office {
    /// A box that holds the invented recipes.
    pub fn open() -> Result<Office, String> {
        let first = genesis::<Book>("recipes")?;
        let mut house = shelf(vec![first.clone()])?;
        for seed in seeds() {
            house.seal(&seed, 0)?;
        }
        let mut held = BTreeMap::from([(first.hash.clone(), first)]);
        for own in house.own()? {
            let object = house.object(&own.key)?;
            held.insert(object.hash.clone(), object);
        }
        Ok(Office(held))
    }

    /// The flags a tab starts from: its name, its epoch and the objects held.
    pub fn flags(&self, actor: &str, epoch: u64) -> Result<String, String> {
        serde_json::to_string(&(actor, epoch, self.objects())).map_err(|error| error.to_string())
    }

    fn objects(&self) -> Vec<Object> {
        self.0.values().cloned().collect()
    }

    /// Keeps what a tab sends, and answers with everything held.
    pub fn send(&mut self, body: &str) -> Result<String, String> {
        let sent: Sent = serde_json::from_str(body).map_err(|error| error.to_string())?;
        self.0
            .extend(sent.objects.into_iter().map(|o| (o.hash.clone(), o)));
        let answer = Stored {
            heads: shelf(self.objects())?
                .heads()?
                .into_values()
                .flatten()
                .collect(),
            objects: self.objects(),
            values: BTreeMap::new(),
        };
        serde_json::to_string(&answer).map_err(|error| error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use prosopon_store::shelf::{Folded, Shelf};
    use viewtree::replica::Store as _;
    use viewtree::state::Part as _;

    use super::{Office, shelf};
    use crate::book::{Book, Change, Entry};
    use crate::seeds::seeds;

    /// The stored form of a write reads back as the write: every field, a time left out, and a removal.
    #[test]
    fn the_box_read_from_its_objects_is_the_writes_folded() -> Result<(), String> {
        let mut office = Office::open()?;
        let removal = Change {
            id: "porridge".to_owned(),
            entry: Entry::Remove,
        };
        let mut tab = shelf(office.objects())?;
        tab.seal(&removal, 1)?;
        let mut sent = Vec::new();
        for own in tab.own()? {
            sent.push(tab.object(&own.key)?);
        }
        office.send(&serde_json::json!({ "objects": sent }).to_string())?;

        let mut written = BTreeMap::new();
        for change in seeds().iter().chain([&removal]) {
            Book::apply(&mut written, change);
        }
        let read = Book::read(&Shelf::<Book>::replica(&office.0)?)?;
        assert_eq!(read, written);
        assert_eq!(read.len(), 2);
        Ok(())
    }
}
