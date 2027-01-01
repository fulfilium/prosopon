//! `web/src/wire/generated/components.ts` declares what it must hold.

use components::look::{PLAIN, WARM, tokens_css, tokens_typ};

#[test]
fn generates_the_settle_inset_and_key_types() {
    let out = components::contract::typescript();
    assert!(out.contains("export type Share = number"), "{out}");
    assert!(out.contains("export type SettleEvent"), "{out}");
    assert!(out.contains("export type Inset = number"), "{out}");
    assert!(out.contains("export type Key"), "{out}");
    assert!(out.contains("export type StackEvent<L>"), "{out}");
}

/// Each stylesheet of a look and its Typst colours are written from it, and the files that the stylesheet names stand beside
/// it. A stale file is rewritten and the test fails, so the next run passes and the change is in the diff.
#[test]
fn every_look_has_its_stylesheet_and_its_typefaces() {
    let web = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../web");
    let looks = [("src/prosopon", PLAIN), ("looks/warm", WARM)];
    let stale: Vec<_> = looks
        .iter()
        .flat_map(|(at, look)| {
            let css = tokens_css(look);
            for named in css.split("url(\"").skip(1) {
                let (file, _) = named.split_once('"').expect("a url ends");
                assert!(web.join(at).join(file).is_file(), "{at} lacks {file}");
            }
            [("tokens.css", css), ("look.typ", tokens_typ(look))].map(|(name, current)| {
                let path = web.join(at).join(name);
                let written = std::fs::read_to_string(&path).is_ok_and(|held| held == current);
                if !written {
                    std::fs::write(&path, &current).expect("a look's file is writable");
                }
                (!written).then(|| format!("{at}/{name}"))
            })
        })
        .flatten()
        .collect();
    assert!(
        stale.is_empty(),
        "{stale:?} was stale and is rewritten; commit it"
    );
}

/// A `var(…)` with no fallback that nothing sets is invalid, and the browser says nothing. Each one in `components.css` is
/// set by both looks, by the sheet, by a part's `prop-` attribute, or by the page.
#[test]
fn every_property_the_parts_need_is_set() {
    const OF_A_PART: [&str; 4] = ["p", "from", "lasts", "shape"];
    const OF_THE_PAGE: [&str; 8] = [
        "control-edge",
        "paper",
        "problem",
        "tag-key",
        "tag-str",
        "tag-comment",
        "tag-num",
        "tag-func",
    ];
    let sheet = uncommented(include_str!("../src/components.css"));
    let looks = [PLAIN, WARM].map(|look| tokens_css(&look));
    let needed = sheet.split("var(--").skip(1).filter_map(|after| {
        let (name, rest) = after.split_at(after.find([')', ','])?);
        rest.starts_with(')').then_some(name)
    });
    let unset: std::collections::BTreeSet<&str> = needed
        .filter(|name| !OF_A_PART.contains(name) && !OF_THE_PAGE.contains(name))
        .filter(|name| {
            let declared = format!("--{name}:");
            !(sheet.contains(&declared) || looks.iter().all(|look| look.contains(&declared)))
        })
        .collect();
    assert!(unset.is_empty(), "read and never set: {unset:?}");
}

fn uncommented(css: &str) -> String {
    let mut parts = css.split("/*");
    let before = parts.next().unwrap_or_default().to_owned();
    parts.fold(before, |out, part| {
        out + part.split_once("*/").map_or("", |(_, after)| after)
    })
}
