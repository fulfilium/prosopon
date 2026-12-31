use viewtree::Kinded;

/// The name of the stream this program listens to: the store's place.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Hearing {
    Place,
}

impl Kinded for Hearing {
    fn kind(&self) -> &'static str {
        match self {
            Hearing::Place => "Place",
        }
    }
}
