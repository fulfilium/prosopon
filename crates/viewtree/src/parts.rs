//! A part's view: what a part of the event clock draws, whose handlers answer the part's own events.

use clocked::Part;

use crate::Node;

/// A part that draws itself, lent what it is lent when it steps. Every handler in its view makes one of its own events,
/// so an owner places the view where it likes and maps it once, by the variant that tags the part's events in its own,
/// and each event the view makes goes back to this part alone.
pub trait View: Part<Ev: 'static> {
    fn view(&self, lent: Self::Lent<'_>) -> Node<Self::Ev>;
}
