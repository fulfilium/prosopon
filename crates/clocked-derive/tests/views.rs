//! A derived product's views are its fields' own views, each mapped once by its field's variant, and a derived sum's
//! view is its variant's, mapped by that variant. So every event a view offers goes back, by locality, to the child
//! that drew it: a run made only of offered events keeps locality for every field.

mod support;

use clocked::Runner;
use clocked::laws::{self, Route};
use clocked_derive::{Part, Views};
use proptest::prelude::*;
use proptest::sample::Index;
use support::{
    Counter, Draft, DraftLent, Event, Sheet, SheetEv, SheetField, SheetOut, SheetReading, Store,
    sheet, store,
};
use viewtree::{Listener, Node, View};

/// A choice of one part: counting, lent the step, or drafting, lent the inner store's limit and label.
#[derive(Part, Views)]
#[part(clock = Event, lent = Store, derive(Clone, Debug, PartialEq))]
pub enum Pick {
    #[part(lent = |s: &Store| &s.step)]
    Counting(Counter),
    #[part(lent = |s: &Store| DraftLent { limit: s.inner.limit, label: &s.inner.label })]
    Drafting(Draft),
}

/// Every message a click or a submit in `node` makes, in order, lazy parts drawn.
fn clicks<M: Clone + 'static>(node: &Node<M>) -> Vec<M> {
    match node {
        Node::Element(element) => element
            .on
            .iter()
            .filter_map(|listener| match listener {
                Listener::Click(m) | Listener::Submit(m) => Some(m.clone()),
                Listener::Input(_)
                | Listener::Keydown(_)
                | Listener::Toggle(_)
                | Listener::Files(_)
                | Listener::Intent(_) => None,
            })
            .chain(element.kids.nodes().flat_map(clicks))
            .collect(),
        Node::Lazy(lazy) => clicks(&lazy.draw()),
        Node::Text(..) | Node::Foreign(..) | Node::Block(..) => Vec::new(),
    }
}

/// The events the sheet's views offer, every field's in turn.
fn offered(sheet: &Sheet, store: &Store) -> Vec<SheetEv> {
    let views = sheet.views(store);
    [views.count, views.draft].iter().flat_map(clicks).collect()
}

/// A run of events, each picked from those the sheet's views offer at that moment.
fn picked(picks: &[Index]) -> Vec<SheetEv> {
    let store = store();
    let mut sheet = sheet();
    let mut runner = Runner::new(Event);
    picks
        .iter()
        .map(|pick| {
            let offered = offered(&sheet, &store);
            let event = offered[pick.index(offered.len())].clone();
            runner.step(&mut sheet, (&store, event.clone()));
            event
        })
        .collect()
}

proptest! {
    #[test]
    fn each_slot_is_its_fields_view_mapped_by_its_variant(picks in prop::collection::vec(any::<Index>(), 0..24)) {
        let store = store();
        let (mut sheet, mut count, mut draft) = (sheet(), Counter(0), Draft(String::new()));
        let mut runner = Runner::new(Event);
        for event in std::iter::once(None).chain(picked(&picks).into_iter().map(Some)) {
            if let Some(event) = event {
                runner.step(&mut sheet, (&store, event.clone()));
                match event {
                    SheetField::Count(event) => {
                        runner.step(&mut count, (Sheet::lent_count(&store), event));
                    }
                    SheetField::Draft(event) => {
                        runner.step(&mut draft, (Sheet::lent_draft(&store), event));
                    }
                }
            }
            let views = sheet.views(&store);
            let alone = (
                count.view(Sheet::lent_count(&store)).map(SheetField::Count),
                draft.view(Sheet::lent_draft(&store)).map(SheetField::Draft),
            );
            prop_assert_eq!(clicks(&views.count), clicks(&alone.0));
            prop_assert_eq!(clicks(&views.draft), clicks(&alone.1));
            prop_assert_eq!(format!("{:?}", views.count), format!("{:?}", alone.0));
            prop_assert_eq!(format!("{:?}", views.draft), format!("{:?}", alone.1));
        }
    }

    #[test]
    fn the_events_the_views_offer_go_back_to_their_field(picks in prop::collection::vec(any::<Index>(), 0..24)) {
        let store = store();
        let run = picked(&picks);
        laws::locality(
            sheet(),
            Counter(0),
            &store,
            Sheet::lent_count(&store),
            &Route {
                event: |event| match event {
                    SheetField::Count(event) => Some(event),
                    SheetField::Draft(_) => None,
                },
                output: |out: SheetOut| match out {
                    SheetField::Count(out) => Some(out),
                    SheetField::Draft(_) => None,
                },
                reading: |reading: SheetReading| Some(reading.count),
            },
            &run,
        );
        laws::locality(
            sheet(),
            Draft(String::new()),
            &store,
            Sheet::lent_draft(&store),
            &Route {
                event: |event| match event {
                    SheetField::Draft(event) => Some(event),
                    SheetField::Count(_) => None,
                },
                output: |out: SheetOut| match out {
                    SheetField::Draft(out) => Some(out),
                    SheetField::Count(_) => None,
                },
                reading: |reading: SheetReading| Some(reading.draft),
            },
            &run,
        );
    }
}

#[test]
fn a_sums_view_is_its_variants_mapped_by_that_variant() {
    let store = store();
    let counting = Pick::Counting(Counter(4));
    let alone = Counter(4).view(Pick::lent_counting(&store));
    assert_eq!(
        clicks(&counting.view(&store)),
        clicks(&alone)
            .into_iter()
            .map(PickVariant::Counting)
            .collect::<Vec<_>>()
    );
    let drafting = Pick::Drafting(Draft("ab".to_owned()));
    let alone = Draft("ab".to_owned()).view(Pick::lent_drafting(&store));
    assert_eq!(
        format!("{:?}", drafting.view(&store)),
        format!("{:?}", alone.map(PickEv::Drafting))
    );
}
