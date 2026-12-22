//! Every piece in every state it has, as a value: the gallery draws it, the laws run over it, and the picture gate
//! photographs it. Each piece's module lists its own states in `catalogue`, and [`all`] joins them.

use viewtree::Node;

use crate::{
    action_sheet, button, checkbox, choice, disclosure, field, item, label, layout, lists, shell,
    toggle,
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
        item::catalogue(),
        layout::catalogue(),
        lists::catalogue(),
        shell::catalogue(),
        button::catalogue(),
        toggle::catalogue(),
        checkbox::catalogue(),
        choice::catalogue(),
        field::catalogue(),
        disclosure::catalogue(),
        action_sheet::catalogue(),
    ]
    .into_iter()
    .flatten()
    .collect()
}
