use viewtree::Kinded;

use crate::model::View;

/// The name of each stream this program listens to: the keys while a view is shown, and the
/// store's place. The keys' slot differs between the views so that a key's frame says which view
/// it was pressed in, and `p` can leave it without asking the model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Hearing {
    Pressing(View),
    Place,
}

impl Kinded for Hearing {
    fn kind(&self) -> &'static str {
        match self {
            Hearing::Pressing(_) => "Pressing",
            Hearing::Place => "Place",
        }
    }
}
