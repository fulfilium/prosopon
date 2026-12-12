use clocked::{Machine, Part, Readout, Reset, Tick};

use crate::gesture::Events;
use crate::toggle::Press;

/// Whether a fold shows its body.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fold {
    Shut,
    Open,
}

impl Fold {
    #[must_use]
    pub fn flip(self) -> Self {
        match self {
            Fold::Shut => Fold::Open,
            Fold::Open => Fold::Shut,
        }
    }
}

/// A fold is a part, so a page keeps its folds as one `Keyed<FoldKey, Fold, ..>`: a press flips the fold it names,
/// and `reconcile` drops the folds whose key has gone. It is lent nothing and answers the state it flipped to.
impl Machine for Fold {
    type Clock = Events;
    type In<'t> = ((), Press);
    type Out = Fold;

    fn step(&mut self, _: Tick<Events>, ((), Press): ((), Press)) -> Fold {
        *self = self.flip();
        *self
    }
}

impl Readout for Fold {
    type Reading = Fold;
    fn reading(&self) -> Fold {
        *self
    }
}

impl Reset for Fold {
    fn reset(&mut self) {
        *self = Fold::Shut;
    }
}

impl Part for Fold {
    type Lent<'t> = ();
    type Ev = Press;
}
