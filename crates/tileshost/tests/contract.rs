//! `web/src/wire/generated/tileshost.ts` declares what it must hold.

#[test]
fn generates_the_drawing() {
    let out = tileshost::contract::typescript();
    for name in ["Drawing<L>", "Drawn<L>", "Crumbs<L>", "Pinned<L>", "Line"] {
        assert!(out.contains(&format!("export type {name}")), "{out}");
    }
}
