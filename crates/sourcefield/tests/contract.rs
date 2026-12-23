//! `web/src/wire/generated/sourcefield.ts` declares what it must hold.

#[test]
fn generates_the_events_effects_and_reading() {
    let out = sourcefield::contract::typescript();
    for name in [
        "SourceEvent",
        "SourceEffect",
        "SourceAnswer",
        "SourceStep",
        "SourceReading",
    ] {
        assert!(out.contains(&format!("export type {name}")), "{out}");
    }
}
