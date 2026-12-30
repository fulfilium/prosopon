//! Which running pages a drawing keeps: each page it draws, and of those it holds behind, the
//! `keep` drawn last. A host lets every other page go.

/// A page a host runs. A page overtaken before it mounted draws nothing, so it is never kept.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(target_arch = "wasm32", derive(serde::Deserialize))]
#[cfg_attr(target_arch = "wasm32", serde(tag = "type", deny_unknown_fields))]
pub enum Running<P> {
    Waiting,
    /// `key` is the leaf it drew last; `seen` counts the host's drawings when it was last drawn.
    Mounted {
        key: u64,
        page: P,
        seen: u64,
    },
}

/// A leaf of a drawing: the key a host draws it under, and its page.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(target_arch = "wasm32", derive(serde::Deserialize))]
#[cfg_attr(target_arch = "wasm32", serde(deny_unknown_fields))]
pub struct Wanted<P> {
    pub key: u64,
    pub page: P,
}

/// What becomes of one running page: drawn at `tiles[i]`, hidden at `behind[i]`, or let go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(target_arch = "wasm32", derive(serde::Serialize))]
#[cfg_attr(target_arch = "wasm32", serde(tag = "type", content = "at"))]
pub enum Fate {
    Drawn(usize),
    Hidden(usize),
    Gone,
}

/// The fate of each of `running`, in its order. Each leaf takes the mounted page that drew it last.
/// Then each of `tiles` that has none, and then of `behind`, takes the first free mounted page of
/// its page, so a new leaf never takes the page of another leaf that is there. Of
/// the pages taken behind, the `keep` drawn last are hidden and the rest are let go.
#[must_use]
pub fn kept<P: PartialEq>(
    running: &[Running<P>],
    tiles: &[Wanted<P>],
    behind: &[Wanted<P>],
    keep: usize,
) -> Vec<Fate> {
    let wanted = || tiles.iter().chain(behind);
    // The leaf each running page goes to, by its place in `wanted`, and when it was drawn last.
    let mut goes: Vec<Option<(usize, u64)>> = running
        .iter()
        .map(|r| match r {
            Running::Waiting => None,
            Running::Mounted { key, page, seen } => wanted()
                .position(|want| want.key == *key && want.page == *page)
                .map(|j| (j, *seen)),
        })
        .collect();
    for (j, want) in wanted().enumerate() {
        if goes.iter().flatten().any(|(taken, _)| *taken == j) {
            continue;
        }
        let free = running.iter().zip(&mut goes).find_map(|(r, to)| match r {
            Running::Mounted { page, seen, .. } if to.is_none() && *page == want.page => {
                Some((to, *seen))
            }
            Running::Mounted { .. } | Running::Waiting => None,
        });
        if let Some((to, seen)) = free {
            *to = Some((j, seen));
        }
    }
    let mut fates = vec![Fate::Gone; running.len()];
    let mut held: Vec<(usize, u64, usize)> = Vec::new();
    for (i, to) in goes.into_iter().enumerate() {
        let Some((j, seen)) = to else { continue };
        match j.checked_sub(tiles.len()) {
            None => fates[i] = Fate::Drawn(j),
            Some(j) => held.push((i, seen, j)),
        }
    }
    held.sort_by_key(|&(_, seen, _)| std::cmp::Reverse(seen));
    for (i, _, j) in held.into_iter().take(keep) {
        fates[i] = Fate::Hidden(j);
    }
    fates
}

/// `kept` over JSON, for the page's host (`web/src/prosopon/tiles.ts`): `{running, tiles, behind,
/// keep}` in, the fates out, `[{type: "Drawn" | "Hidden", at} | {type: "Gone"}]`.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn running_kept(asked: &str) -> Result<String, wasm_bindgen::JsError> {
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Asked {
        running: Vec<Running<String>>,
        tiles: Vec<Wanted<String>>,
        behind: Vec<Wanted<String>>,
        keep: usize,
    }
    let a: Asked = serde_json::from_str(asked)
        .map_err(|e| wasm_bindgen::JsError::new(&format!("running_kept: {e}")))?;
    serde_json::to_string(&kept(&a.running, &a.tiles, &a.behind, a.keep))
        .map_err(|e| wasm_bindgen::JsError::new(&format!("running_kept: {e}")))
}
