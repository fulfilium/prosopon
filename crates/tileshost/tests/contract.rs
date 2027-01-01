//! `web/src/wire/generated/tileshost.ts` declares what it must hold.

#[test]
fn generates_the_drawing() {
    let out = tileshost::contract::typescript();
    for name in [
        "Drawing<L>",
        "Window<L>",
        "Line",
        "Touch",
        "Press",
        "Answer",
    ] {
        assert!(out.contains(&format!("export type {name}")), "{out}");
    }
}
