//! The laws that hold for every node, run over every piece in every state it has.

use components::catalogue::all;
use components::laws::{draw_is_idempotent, thumb_size};

#[test]
fn every_state_obeys_the_laws() {
    for (at, entry) in all().iter().enumerate() {
        thumb_size(&entry.node);
        draw_is_idempotent(|| all().swap_remove(at).node);
    }
}
