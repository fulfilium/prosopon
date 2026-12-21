//! `web/src/wire/generated/components.ts` is declared here, once.

#[test]
fn generates_the_settle_pointer_inset_and_key_types() {
    let out = components::contract::typescript();
    assert!(out.contains("export type Share = number"), "{out}");
    assert!(out.contains("export type SettleEvent"), "{out}");
    assert!(out.contains("export type PointerEvent"), "{out}");
    assert!(out.contains("export type Inset = number"), "{out}");
    assert!(out.contains("export type Key"), "{out}");
    assert!(out.contains("export type StackEvent<L>"), "{out}");
    if let Ok(dir) = std::env::var("TS_RS_EXPORT_DIR") {
        std::fs::create_dir_all(&dir).expect("the export directory is writable");
        std::fs::write(std::path::Path::new(&dir).join("components.ts"), out)
            .expect("components.ts is writable");
    }
}
