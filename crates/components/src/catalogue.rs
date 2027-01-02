//! Every piece in every state it has, as a value: the gallery draws it, the laws run over it, and the picture gate
//! photographs it. Each piece's module lists its own states in `catalogue`, and [`all`] joins them.

use partnames::Node;

use crate::{
    action_sheet, bottom, button, checkbox, choice, code, disclosure, field, film, home, instant,
    item, label, layout, lists, mention, offers, scale, senses, sentence, sheet, shell, slider,
    talk, toggle, topline, unfolds,
};

/// One piece in one state. The nodes answer nothing: the gallery draws states and takes no part in them.
pub struct Catalogued {
    pub piece: &'static str,
    pub state: &'static str,
    pub node: Node<()>,
}

/// The states of one piece, each named, in the order given.
pub(crate) fn states(
    piece: &'static str,
    states: impl IntoIterator<Item = (&'static str, Node<()>)>,
) -> Vec<Catalogued> {
    states
        .into_iter()
        .map(|(state, node)| Catalogued { piece, state, node })
        .collect()
}

/// The catalogue of every module that provides a piece.
#[must_use]
pub fn all() -> Vec<Catalogued> {
    [
        label::catalogue(),
        senses::catalogue(),
        sentence::catalogue(),
        item::catalogue(),
        mention::catalogue(),
        scale::catalogue(),
        unfolds::catalogue(),
        layout::catalogue(),
        lists::catalogue(),
        shell::catalogue(),
        topline::catalogue(),
        talk::catalogue(),
        button::catalogue(),
        offers::catalogue(),
        toggle::catalogue(),
        checkbox::catalogue(),
        choice::catalogue(),
        slider::catalogue(),
        home::catalogue(),
        bottom::catalogue(),
        field::catalogue(),
        field::entries(),
        instant::catalogue(),
        code::catalogue(),
        film::catalogue(),
        disclosure::catalogue(),
        foot(),
        sheet::catalogue(),
        action_sheet::catalogue(),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// The lines at the foot, which `viewtree::gap` draws.
fn foot() -> Vec<Catalogued> {
    let try_now = || crate::button("Try now", crate::Go::Act(()));
    let words = || crate::line("Trying\u{2026}", []);
    let act = || crate::line("No connection. What you write is kept here.", [try_now()]);
    let two = || {
        crate::pinned(vec![
            crate::line("Something arrived that could not be opened.", []),
            act(),
        ])
    };
    states(
        "pinned",
        [
            ("words", crate::pinned(words())),
            ("words and an act", crate::pinned(act())),
            ("two lines", two()),
        ],
    )
}
