//! `web/src/wire/generated/tileshost.ts` is declared here, once.

#[test]
fn generates_the_drawing() {
    let out = tileshost::contract::typescript();
    for name in ["Drawing<L>", "Drawn<L>", "Crumbs<L>", "Pinned<L>", "Line"] {
        assert!(out.contains(&format!("export type {name}")), "{out}");
    }
    if let Ok(dir) = std::env::var("TS_RS_EXPORT_DIR") {
        std::fs::create_dir_all(&dir).expect("the export directory is writable");
        std::fs::write(std::path::Path::new(&dir).join("tileshost.ts"), out)
            .expect("tileshost.ts is writable");
    }
}
