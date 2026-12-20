//! The desk's address is the whole of its state: a page opened and the address read back draw the same leaves.

use prosopon_tiles::Desk;

fn leaves(desk: &Desk) -> Vec<String> {
    let d = desk.drawing();
    d.tiles
        .iter()
        .map(|t| t.leaf.clone())
        .chain(d.behind.iter().map(|b| b.leaf.clone()))
        .collect()
}

fn at(width: u32) -> Desk {
    let mut desk = Desk::default();
    desk.room(width, 800);
    desk
}

#[test]
fn a_note_opened_beside_the_list_is_drawn_beside_it_when_the_room_allows() {
    let mut wide = at(1280);
    let address = wide.requested(None, "/note/2");
    wide.changed(&address);
    let drawn: Vec<String> = wide
        .drawing()
        .tiles
        .iter()
        .map(|t| t.leaf.clone())
        .collect();
    assert_eq!(drawn, ["/", "/note/2"]);

    let mut narrow = at(390);
    narrow.changed(&address);
    let drawn: Vec<String> = narrow
        .drawing()
        .tiles
        .iter()
        .map(|t| t.leaf.clone())
        .collect();
    assert_eq!(drawn, ["/note/2"]);
    assert_eq!(leaves(&narrow), ["/note/2", "/"]);
}

#[test]
fn the_address_a_request_answers_reads_back_as_the_same_pages() {
    let mut desk = at(1280);
    let first = desk.requested(None, "/note/1");
    desk.changed(&first);
    let held = desk.requested(None, "/outline");
    desk.changed(&held);
    let second = desk.requested(None, "/note/2");
    desk.changed(&second);
    let before = leaves(&desk);

    let mut other = at(1280);
    other.changed(&second);
    assert_eq!(leaves(&other), before);
    assert!(before.contains(&"/outline".to_string()));
}
