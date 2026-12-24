//! Things cross the bridge as they are, and what does not say bytes is refused.

use proptest::prelude::*;
use prosopon::{Device, Effect, Input, Keeping, Never, Nothing, Thing};
use viewtree::{Beside, Whose};

type In = Input<Nothing, Never, u32, u32, Beside>;

fn read<T: prodrome_json::FromJson>(json: &serde_json::Value) -> Option<T> {
    prodrome_json::from_slice(json.to_string().as_bytes()).ok()
}

proptest! {
    #[test]
    fn a_thing_is_read_as_it_was_written(bytes: Vec<u8>) {
        let thing = Thing::from(bytes);
        let told = serde_json::json!({ "type": "Added", "ask": 3, "whose": "Outside", "things": [thing] });
        let Some(Input::Added { ask: 3, whose: Whose::Outside, things }) = read::<In>(&told) else {
            return Err(TestCaseError::fail("read as another input"));
        };
        prop_assert_eq!(things, [thing]);
    }
}

#[test]
fn what_the_host_says_is_read_once_and_nothing_else_is() {
    let device = |json| read::<Device>(&json);
    let held = vec![Thing::from("oats".to_owned())];
    assert_eq!(
        device(serde_json::json!({ "type": "Clearable", "things": ["b2F0cw=="] })),
        Some(Device::Clearable { things: held })
    );
    assert_eq!(
        device(serde_json::json!({ "type": "Barred" })),
        Some(Device::Barred)
    );
    assert_eq!(
        device(serde_json::json!({ "type": "Lasting", "things": ["not base64"] })),
        None
    );
    assert_eq!(device(serde_json::json!({ "type": "Lasting" })), None);
    let kept = serde_json::json!({ "type": "Kept", "ask": 7, "keeping": "NoRoom" });
    assert!(matches!(
        read::<In>(&kept),
        Some(Input::Kept {
            ask: 7,
            keeping: Keeping::NoRoom
        })
    ));
}

/// The host stores a thing under this name, so what is already on a device is found by it.
#[test]
fn a_thing_goes_to_the_host_under_its_sha_256() {
    assert_eq!(
        serde_json::json!(Effect::<u32, serde_json::Value, Never>::Keep {
            ask: 7,
            whose: Whose::Person,
            things: vec![Thing::from("abc".to_owned())]
        }),
        serde_json::json!({ "type": "Keep", "ask": 7, "whose": "Person", "things": [
            { "name": "ungWv48Bz+pBQUDeXa4iI7ADYaOWF3qctBD/YfIAFa0=", "thing": "YWJj" }
        ] })
    );
}
