//! `web/src/wire/generated/sourcefield.ts` is declared here, once.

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
    if let Ok(dir) = std::env::var("TS_RS_EXPORT_DIR") {
        std::fs::create_dir_all(&dir).expect("the export directory is writable");
        std::fs::write(std::path::Path::new(&dir).join("sourcefield.ts"), out)
            .expect("sourcefield.ts is writable");
    }
}
