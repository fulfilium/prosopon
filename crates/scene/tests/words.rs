//! The words of a scene name what `each_drawn` names, in its order, with nothing lost but the parts of an alpha that a
//! byte cannot hold.

use std::convert::Infallible;

use proptest::prelude::*;
use scene::{Affine, FILL, Frame, Group, Item, Look, Opacity, Rect, Scene};

type Plain = Scene<(), Infallible>;

fn number() -> impl Strategy<Value = f32> {
    -400.0f32..400.0
}

fn fill() -> impl Strategy<Value = Item<(), Infallible>> {
    (
        proptest::array::uniform6(number()),
        proptest::array::uniform5(number()),
        any::<u32>(),
    )
        .prop_map(
            |([a, b, c, d, e, f], [x, y, w, h, round], rgba)| Item::Fill {
                to: Affine { a, b, c, d, e, f },
                rect: Rect { x, y, w, h },
                round,
                rgba,
            },
        )
}

fn scene() -> impl Strategy<Value = Plain> {
    let of = |items| Scene {
        items,
        regions: Vec::new(),
    };
    let group = |(turns, opacity, scene)| {
        Item::Group(Box::new(Group {
            frame: Frame::of(Affine::turn(turns)).expect("a turn has an inverse"),
            opacity: Opacity::clamped(opacity),
            scene,
        }))
    };
    proptest::collection::vec(fill(), 0..6)
        .prop_map(of)
        .prop_recursive(3, 24, 4, move |inner| {
            let one = prop_oneof![fill(), (0.0f32..1.0, 0.0f64..=1.0, inner).prop_map(group)];
            proptest::collection::vec(one, 0..5).prop_map(of)
        })
}

proptest! {
    #[test]
    fn the_words_are_the_fills_that_are_drawn(scene in scene()) {
        let words = scene.fills();
        let (fills, rest) = words.as_chunks::<FILL>();
        let mut read = fills.iter();
        scene.each_drawn(Look::PLAIN, &mut |look, item| {
            let Item::Fill { rect, round, rgba, .. } = *item else { return };
            let said = read.next().expect("a fill for each that is drawn");
            let [a, b, c, d, e, f, x, y, w, h, corner] =
                std::array::from_fn(|n| f32::from_bits(said[n]));
            assert_eq!(Affine { a, b, c, d, e, f }, look.to);
            assert_eq!((Rect { x, y, w, h }, corner), (rect, round));
            assert_eq!(said[11] >> 8, rgba >> 8);
            let alpha = f64::from(rgba & 0xff) * look.opacity.get();
            assert!((f64::from(said[11] & 0xff) - alpha).abs() <= 0.5);
        });
        prop_assert_eq!(read.next(), None);
        prop_assert!(rest.is_empty());
    }
}
