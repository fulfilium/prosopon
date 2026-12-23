//! `web/src/wire/generated/components.ts` declares what it must hold.

#[test]
fn generates_the_settle_pointer_inset_and_key_types() {
    let out = components::contract::typescript();
    assert!(out.contains("export type Share = number"), "{out}");
    assert!(out.contains("export type SettleEvent"), "{out}");
    assert!(out.contains("export type PointerEvent"), "{out}");
    assert!(out.contains("export type Inset = number"), "{out}");
    assert!(out.contains("export type Key"), "{out}");
    assert!(out.contains("export type StackEvent<L>"), "{out}");
}

/// `web/src/prosopon/tokens.css` holds the durations of `components::motion`. A stale file is rewritten and the test fails, so
/// the next run passes and the change is in the diff.
#[test]
fn tokens_css_holds_the_durations() {
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../web/src/prosopon/tokens.css");
    let held = std::fs::read_to_string(&path).expect("tokens.css is beside components.css");
    let current = components::contract::tokens_css(&held);
    if current != held {
        std::fs::write(&path, &current).expect("tokens.css is writable");
        panic!("tokens.css was stale and is rewritten; commit it");
    }
}
