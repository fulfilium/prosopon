//! The keys that the devices of Ada and Bo hold.

use prodrome::sign::{PublicKey, Secret};
use prosopon::{Thing, Unsigned};
use prosopon_store::proof;
use prosopon_talk::pair::Side;

fn secret(side: Side) -> Secret {
    let seed = match side {
        Side::Ada => "b",
        Side::Bo => "c",
    };
    Secret::new(&seed.repeat(64)).expect("64 hex digits")
}

/// Ada's key and Bo's.
pub fn keys() -> [PublicKey; 2] {
    [Side::Ada, Side::Bo].map(|side| secret(side).public())
}

/// What the device of this side makes of what its page asks it to sign.
pub fn signed(side: Side, unsigned: &Unsigned) -> Thing {
    proof::signed(unsigned, &secret(side)).expect("the page asks for a signature of an object")
}
