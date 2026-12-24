//! A move of the address is the person's: the page shows the place at once, whatever waits, and lets in nothing else.

use prosopon_example::lines::Lines;
use serde_json::json;
use viewtree::News;
use viewtree::host::Host;

/// The Lines page at its list, in view, where one turn of the clock waits.
fn waiting() -> Host<Lines> {
    let (mut host, _) = Host::<Lines>::start(&json!({"hash": ""}).to_string()).expect("it starts");
    host.look(None, &(0..200).collect::<Vec<_>>());
    turned(&mut host);
    assert_eq!(host.news(), Ok(told(News::Changed { rows: 1 })));
    host
}

/// What the page tells its reader.
fn told(news: News) -> String {
    serde_json::to_string(&news).expect("news is written")
}

/// The clock answers the page's last ask of it.
fn turned(host: &mut Host<Lines>) {
    let asked: serde_json::Value =
        serde_json::from_str(&host.effects().expect("effects")).expect("JSON");
    let ask = &asked[0]["ask"];
    let reply = json!({"type": "Answered", "ask": ask}).to_string();
    host.reply(&reply, b"0".to_vec())
        .expect("a reply")
        .expect("a live ask");
}

fn moved(host: &mut Host<Lines>, hash: &str) {
    let told = json!({"type": "Moved", "hash": hash}).to_string();
    host.input(&told)
        .expect("an input")
        .expect("a move asks nothing");
}

#[test]
fn a_move_to_the_place_in_view_leaves_what_waits_waiting() {
    let mut host = waiting();
    moved(&mut host, "#");
    assert_eq!(host.news(), Ok(told(News::Changed { rows: 1 })));
}

/// The rows that waited are not in view at the new place, so nothing waits there or on the way back.
#[test]
fn a_move_to_another_place_leaves_nothing_waiting() {
    let mut host = waiting();
    moved(&mut host, "#line-3");
    assert_eq!(host.news(), Ok(told(News::None)));
    moved(&mut host, "");
    assert_eq!(host.news(), Ok(told(News::None)));
    host.look(None, &(0..400).collect::<Vec<_>>());
    turned(&mut host);
    assert_eq!(host.news(), Ok(told(News::Changed { rows: 1 })));
}
