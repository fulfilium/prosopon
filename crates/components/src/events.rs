//! The clock on which the folds, the sheet and the stack step.

use clocked::Clock;

/// One tick for each event of the page that a machine hears.
pub struct Events;
impl Clock for Events {}
