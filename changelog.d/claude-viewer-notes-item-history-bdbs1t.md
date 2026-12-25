# Changelog

- The viewer's history of an item shows each event's note under what happened, as text. A long note is cut at three lines and opens in place, and a web address in a note is a link that shows the whole address.
- Breaking, `prosopon_store::list::Event` carries `note`, the runs of words and links that `prosopon_store::note::runs` reads. To upgrade, ONE way: where you build or destructure an `Event`, give it `note: note::runs(text)`, or `note: Vec::new()` for none. There is no separate UPGRADING file, so this entry is the upgrade note.
