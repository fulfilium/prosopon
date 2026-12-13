//! The six laws of `Layers`, as properties over generated sequences of events.

use std::collections::BTreeMap;

use clocked::{Machine, Part, Readout, Reset, Runner, Tick};
use components::gesture::Events;
use components::layers::{Event, Focus, Key, Layer, LayerId, Layers, Opener, Told};
use proptest::prelude::*;
use scene::{Point, Rect, Scene};

/// A layer that records the keys it hears.
#[derive(Default)]
struct Heard(Vec<Key>);

impl Machine for Heard {
    type Clock = Events;
    type In<'t> = ((), Key);
    type Out = Key;
    fn step(&mut self, _: Tick<Events>, ((), key): ((), Key)) -> Key {
        self.0.push(key);
        key
    }
}
impl Readout for Heard {
    type Reading = Vec<Key>;
    fn reading(&self) -> Vec<Key> {
        self.0.clone()
    }
}
impl Reset for Heard {
    fn reset(&mut self) {
        self.0.clear();
    }
}
impl Part for Heard {
    type Lent<'t> = ();
    type Ev = Key;
}

type Stack = Layers<Heard, (), 4>;

const NAMES: [LayerId; 5] = [
    LayerId("a"),
    LayerId("b"),
    LayerId("c"),
    LayerId("d"),
    LayerId("toast"),
];

fn stack() -> (Stack, Runner<Events>) {
    (
        Layers::new(Heard::default, |(), _| Some(())),
        Runner::new(Events),
    )
}

fn step(s: &mut Stack, r: &mut Runner<Events>, e: Event) -> Told<Key> {
    r.step(s, (&(), e))
}

fn id() -> impl Strategy<Value = LayerId> {
    (0..NAMES.len()).prop_map(|i| NAMES[i])
}

fn opener() -> impl Strategy<Value = Opener> {
    prop_oneof![Just(Opener::Page), "[a-z]{1,4}".prop_map(Opener::Field)]
}

fn layer() -> impl Strategy<Value = Layer> {
    prop_oneof![opener().prop_map(Layer::Modal), Just(Layer::Floating)]
}

fn key() -> impl Strategy<Value = Key> {
    prop_oneof![Just(Key::Escape), Just(Key::Tab), Just(Key::ShiftTab)]
}

fn event() -> impl Strategy<Value = Event> {
    prop_oneof![
        (id(), layer()).prop_map(|(i, l)| Event::Push(i, l)),
        Just(Event::Pop),
        id().prop_map(Event::Remove),
        key().prop_map(Event::Key),
    ]
}

fn events() -> impl Strategy<Value = Vec<Event>> {
    proptest::collection::vec(event(), 0..24)
}

fn run(events: &[Event]) -> (Stack, Runner<Events>) {
    let (mut s, mut r) = stack();
    for e in events {
        step(&mut s, &mut r, e.clone());
    }
    (s, r)
}

proptest! {
    /// Laws 1 and 3: a key reaches the head and no other layer, and focus is the head's alone, so a layer below a
    /// modal head, and a floating one, hears nothing and holds nothing.
    #[test]
    fn a_key_goes_to_the_head_alone(before in events(), key in key()) {
        let (mut s, mut r) = run(&before);
        let heard: BTreeMap<_, _> = s.parts();
        let head = s.head();
        let told = step(&mut s, &mut r, Event::Key(key));
        let mut want = heard;
        if let Some(head) = head {
            want.get_mut(&head).expect("the head is held").push(key);
            prop_assert_eq!(told, Told::Layer(head, key));
        } else {
            prop_assert_eq!(told, Told::Nothing);
        }
        prop_assert_eq!(s.parts(), want);
        prop_assert_eq!(s.focus(), head.map_or(Focus::Page, Focus::On));
    }

    /// Law 2: a modal layer's pop gives focus back to its opener and leaves the stack as it was.
    #[test]
    fn push_then_pop_is_the_identity_on_focus(before in events(), id in id(), opener in opener()) {
        let (mut s, mut r) = run(&before);
        // A layer already held stays where it is, and a full stack refuses: neither is a push.
        if s.order().contains(&id) || s.order().len() == 4 {
            return Ok(());
        }
        let (order, focus, parts) = (s.order(), s.focus(), s.parts());
        step(&mut s, &mut r, Event::Push(id, Layer::Modal(opener.clone())));
        prop_assert_eq!(s.focus(), Focus::On(id));
        let told = step(&mut s, &mut r, Event::Pop);
        prop_assert_eq!(told, Told::Focus(opener));
        prop_assert_eq!((s.order(), s.focus(), s.parts()), (order, focus, parts));
    }

    /// Law 4: floating layers are above modal ones, and where a floating layer's region lies over a target of the head's,
    /// a press lands on the head's.
    #[test]
    fn a_toast_claims_nothing_over_the_head(
        before in events(),
        cells in proptest::collection::vec((0usize..5, 0i8..4, 0i8..4, 1i8..4, 1i8..4), 0..12),
        at in (0i8..8, 0i8..8),
    ) {
        let (s, _) = run(&before);
        prop_assert!(s.order().starts_with(s.floating()));
        prop_assert_eq!(s.order().get(s.floating().len()).copied(), s.head());
        // Each layer's scene holds its own regions, each answering the layer's name.
        let mut scenes: BTreeMap<LayerId, Scene<LayerId, ()>> = BTreeMap::new();
        for (who, x, y, w, h) in cells {
            scenes.entry(NAMES[who]).or_insert_with(|| Scene::with_capacity(0, 4)).regions.push((
                Rect { x: f32::from(x), y: f32::from(y), w: f32::from(w), h: f32::from(h) },
                NAMES[who],
            ));
        }
        let mut drawn = Scene::with_capacity(0, 0);
        s.compose(&mut drawn, |id| scenes.get(&id));
        let point = Point { x: f32::from(at.0), y: f32::from(at.1) };
        if let Some(head) = s.head()
            && scenes.get(&head).is_some_and(|sc| sc.hit(point).is_some())
        {
            prop_assert_eq!(drawn.hit(point), Some(head));
        }
    }

    /// Law 5: a reset empties the stack and leaves focus on the page.
    #[test]
    fn reset_leaves_the_page(before in events()) {
        let (mut s, _) = run(&before);
        s.reset();
        prop_assert!(s.order().is_empty());
        prop_assert!(s.parts().is_empty());
        prop_assert_eq!(s.focus(), Focus::Page);
    }

    /// Law 6: removing a layer that is not the head leaves the head, the focus and the other layers as they were.
    #[test]
    fn removing_below_the_head_changes_nothing_else(before in events(), gone in id()) {
        let (mut s, mut r) = run(&before);
        if s.head() == Some(gone) {
            return Ok(());
        }
        let (head, focus) = (s.head(), s.focus());
        let others: BTreeMap<_, _> = s.parts().into_iter().filter(|(k, _)| *k != gone).collect();
        let told = step(&mut s, &mut r, Event::Remove(gone));
        prop_assert_eq!(told, Told::Nothing);
        prop_assert_eq!((s.head(), s.focus()), (head, focus));
        prop_assert_eq!(s.parts(), others);
        prop_assert!(!s.order().contains(&gone));
    }
}
