//! Which running pages a drawing keeps: each page it draws, and of those it holds behind, the
//! `keep` drawn last. A host lets every other page go.

/// A page a host runs. A page that has not mounted, because its code is on the way or could not be had, draws nothing,
/// so it is never kept.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(target_arch = "wasm32", derive(serde::Deserialize))]
#[cfg_attr(target_arch = "wasm32", serde(tag = "type", deny_unknown_fields))]
pub enum Running<P> {
    Waiting,
    /// It was last drawn as `page`, a part of `text`; `seen` counts the host's drawings then.
    Mounted {
        page: P,
        text: P,
        seen: u64,
    },
}

/// An open page, and the text it is a part of (`Page::text`).
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(target_arch = "wasm32", derive(serde::Deserialize))]
#[cfg_attr(target_arch = "wasm32", serde(deny_unknown_fields))]
pub struct Wanted<P> {
    pub page: P,
    pub text: P,
}

/// What becomes of one running page: drawn at `drawn[i]`, hidden at `out[i]`, or let go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(target_arch = "wasm32", derive(serde::Serialize))]
#[cfg_attr(target_arch = "wasm32", serde(tag = "type", content = "at"))]
pub enum Fate {
    Drawn(usize),
    Hidden(usize),
    Gone,
}

/// The fate of each of `running`, in its order. Each open page goes on where it runs. Then each of
/// `drawn` that runs nowhere, and then of `out`, takes the first running page of its text that is
/// free, so a page of a text never takes the place of another part of it that is open. Of the pages
/// taken by `out`, the `keep` drawn last are hidden and the rest are let go.
#[must_use]
pub fn kept<P: PartialEq>(
    running: &[Running<P>],
    drawn: &[Wanted<P>],
    out: &[Wanted<P>],
    keep: usize,
) -> Vec<Fate> {
    let wanted = || drawn.iter().chain(out);
    // The open page each running page goes to, by its place in `wanted`, and when it was drawn last.
    let mut goes: Vec<Option<(usize, u64)>> = running
        .iter()
        .map(|r| match r {
            Running::Waiting => None,
            Running::Mounted { page, seen, .. } => wanted()
                .position(|want| want.page == *page)
                .map(|j| (j, *seen)),
        })
        .collect();
    for (j, want) in wanted().enumerate() {
        if goes.iter().flatten().any(|(taken, _)| *taken == j) {
            continue;
        }
        let free = running.iter().zip(&mut goes).find_map(|(r, to)| match r {
            Running::Mounted { text, seen, .. } if to.is_none() && *text == want.text => {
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
        match j.checked_sub(drawn.len()) {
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

/// `kept` over JSON, for the page's host (`web/src/prosopon/tiles.ts`): `{running, drawn, out, keep}` in, the fates out, `[{type: "Drawn" | "Hidden", at} | {type: "Gone"}]`.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn running_kept(asked: &str) -> Result<String, wasm_bindgen::JsError> {
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Asked {
        running: Vec<Running<String>>,
        drawn: Vec<Wanted<String>>,
        out: Vec<Wanted<String>>,
        keep: usize,
    }
    let a: Asked = serde_json::from_str(asked)
        .map_err(|e| wasm_bindgen::JsError::new(&format!("running_kept: {e}")))?;
    serde_json::to_string(&kept(&a.running, &a.drawn, &a.out, a.keep))
        .map_err(|e| wasm_bindgen::JsError::new(&format!("running_kept: {e}")))
}
