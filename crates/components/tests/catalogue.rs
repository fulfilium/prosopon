//! The laws that hold for every node, run over every piece in every state it has.

use components::catalogue::all;
use components::laws::{draw_is_idempotent, one_main_act, thumb_size};
use components::{Back, Body, Go, label, page};
use viewtree::Node;

#[test]
fn every_state_obeys_the_laws() {
    for (at, entry) in all().iter().enumerate() {
        thumb_size(&entry.node);
        one_main_act(&entry.node);
        draw_is_idempotent(|| all().swap_remove(at).node);
    }
}

#[test]
#[should_panic(expected = "a second main act")]
fn a_page_in_a_page_has_two_main_acts() {
    let acting = |body: Node<()>| Body::Acting(body, "Add".into(), Ok(Go::Act(())));
    let inner = page("Inner", Back::Nowhere, acting(label("Two cups of flour")));
    one_main_act(&page("Outer", Back::Nowhere, acting(inner)));
}
