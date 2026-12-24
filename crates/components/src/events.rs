//! The clock of the machines that parts keep.

use clocked::Clock;

/// One tick for each event of the page that a machine hears.
pub struct Events;
impl Clock for Events {}
