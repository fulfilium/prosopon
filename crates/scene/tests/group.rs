//! The laws of the wrapper item: `Affine` is a monoid, `hit` goes through a frame by its inverse, and an item at
//! opacity 0 is not drawn and holds no point. `Opacity` is a `Share`, whose range its type holds.

use proptest::prelude::*;
use scene::{Affine, Frame, Group, Item, Look, Opacity, Point, Rect, Scene};

type Plain = Scene<u8, ()>;

/// Whole numbers, whose products and sums are exact in `f32`.
fn affine() -> impl Strategy<Value = Affine> {
    proptest::array::uniform6(-4i8..=4).prop_map(|[a, b, c, d, e, f]| Affine {
        a: f32::from(a),
        b: f32::from(b),
        c: f32::from(c),
        d: f32::from(d),
        e: f32::from(e),
        f: f32::from(f),
    })
}

/// A frame whose inverse is exact too: a turn by quarters, a flip, a scale by a power of two and a whole-number shift.
fn frame() -> impl Strategy<Value = Frame> {
    (0u8..4, any::<bool>(), -2i8..=2, -8i8..=8, -8i8..=8).prop_map(|(turns, flip, zoom, x, y)| {
        let turn = (0..turns).fold(Affine::IDENTITY, |at, _| {
            at.then(Affine {
                a: 0.0,
                b: 1.0,
                c: -1.0,
                d: 0.0,
                e: 0.0,
                f: 0.0,
            })
        });
        let flipped = turn.then(Affine::scale(if flip { -1.0 } else { 1.0 }, 1.0));
        let scaled = flipped.then(Affine::scale(
            2f32.powi(i32::from(zoom)),
            2f32.powi(i32::from(zoom)),
        ));
        let at = scaled.then(Affine::translate(f32::from(x), f32::from(y)));
        Frame::of(at).expect("a turn, a flip, a zoom and a shift have an inverse")
    })
}

fn opacity() -> impl Strategy<Value = Opacity> {
    prop_oneof![
        Just(Opacity::EMPTY),
        Just(Opacity::FULL),
        Just(Opacity::clamped(0.5))
    ]
}

fn rect() -> impl Strategy<Value = Rect> {
    (-4i8..4, -4i8..4, 1i8..5, 1i8..5).prop_map(|(x, y, w, h)| Rect {
        x: f32::from(x),
        y: f32::from(y),
        w: f32::from(w),
        h: f32::from(h),
    })
}

fn fill(to: Affine, rect: Rect) -> Item<u8, ()> {
    Item::Fill {
        to,
        rect,
        round: 0.5,
        rgba: 0,
    }
}

/// A group that holds one region, answering `n`.
fn group(frame: Frame, opacity: Opacity, rect: Rect, n: u8) -> Item<u8, ()> {
    let mut scene = Plain::with_capacity(1, 1);
    scene.items.push(fill(Affine::IDENTITY, rect));
    scene.regions.push((rect, n));
    Item::Group(Box::new(Group {
        frame,
        opacity,
        scene,
    }))
}

fn scene_of(items: Vec<Item<u8, ()>>) -> Plain {
    Scene {
        items,
        regions: Vec::new(),
    }
}

/// The middle of the unit square whose top left is `(x, y)`.
fn middle(x: f32, y: f32) -> Point {
    Point {
        x: x + 0.5,
        y: y + 0.5,
    }
}

proptest! {
    #[test]
    fn affine_is_a_monoid(x in affine(), y in affine(), z in affine(), at in (-8i8..8, -8i8..8)) {
        prop_assert_eq!(Affine::IDENTITY.then(x), x);
        prop_assert_eq!(x.then(Affine::IDENTITY), x);
        prop_assert_eq!(x.then(y).then(z), x.then(y.then(z)));
        let p = Point { x: f32::from(at.0), y: f32::from(at.1) };
        prop_assert_eq!(x.then(y).apply(p), y.apply(x.apply(p)));
    }

    /// A point is in a framed region exactly when its inverse image is in the region, and the image of a point in the
    /// region is in the framed region; two frames are one frame, the first then the second.
    #[test]
    fn hit_goes_through_the_inverse(frame in frame(), inner in frame(), rect in rect(), p in (-40i16..40, -40i16..40)) {
        let at = Point { x: f32::from(p.0) / 2.0, y: f32::from(p.1) / 2.0 };
        let scene = scene_of(vec![group(frame, Opacity::FULL, rect, 7)]);
        prop_assert_eq!(scene.hit(at).is_some(), rect.holds(frame.back(at)));
        let q = middle(rect.x, rect.y);
        prop_assert_eq!(scene.hit(frame.forward().apply(q)), Some(7));

        let mut nested = Plain::with_capacity(1, 0);
        nested.items.push(group(inner, Opacity::FULL, rect, 7));
        let through_both = scene_of(vec![Item::Group(Box::new(Group { frame, opacity: Opacity::FULL, scene: nested }))]);
        let composed = Frame::of(inner.forward().then(frame.forward())).expect("two frames compose to one");
        let through_one = scene_of(vec![group(composed, Opacity::FULL, rect, 7)]);
        prop_assert_eq!(through_both.hit(at), through_one.hit(at));
    }

    /// A placed fill is drawn as a group in that frame draws the plain fill, wherever the two stand.
    #[test]
    fn a_placed_fill_is_a_group_of_a_plain_one(outer in frame(), opacity in opacity(), to in frame(), rect in rect()) {
        let looks = |item| {
            let inner = scene_of(vec![item]);
            let scene = scene_of(vec![Item::Group(Box::new(Group { frame: outer, opacity, scene: inner }))]);
            let mut looks = Vec::new();
            scene.each_drawn(Look::PLAIN, &mut |look, _| looks.push(look));
            looks
        };
        prop_assert_eq!(
            looks(fill(to.forward(), rect)),
            looks(group(to, Opacity::FULL, rect, 0))
        );
    }

    /// Of groups laid over one rectangle, the last one that shows answers; one at opacity 0 neither answers nor is
    /// walked, and the look of what is walked is its frames' composition and its opacities' product.
    #[test]
    fn opacity_zero_is_neither_drawn_nor_held(shows in proptest::collection::vec((opacity(), frame()), 0..6)) {
        let rect = Rect { x: 0.0, y: 0.0, w: 1.0, h: 1.0 };
        let items: Vec<_> = shows
            .iter()
            .zip(0u8..)
            .map(|(&(opacity, frame), n)| group(frame, opacity, rect, n))
            .collect();
        let scene = scene_of(items);
        let seen = shows.iter().zip(0u8..).filter(|((o, _), _)| *o != Opacity::EMPTY);
        // Each group is aimed at its own image of the middle of the rectangle.
        for &(_, frame) in &shows {
            let at = frame.forward().apply(middle(0.0, 0.0));
            let answered = scene.hit(at);
            // The last group that shows and holds the point answers; none at opacity 0 does.
            let holders: Vec<u8> = seen
                .clone()
                .filter(|((_, f), _)| rect.holds(f.back(at)))
                .map(|(_, m)| m)
                .collect();
            prop_assert_eq!(answered, holders.last().copied());
        }
        let mut looks = Vec::new();
        scene.each_drawn(Look::PLAIN, &mut |look, _| looks.push(look));
        let want: Vec<Look> = shows
            .iter()
            .filter(|(o, _)| *o != Opacity::EMPTY)
            .map(|&(opacity, frame)| Look::PLAIN.within(frame, opacity))
            .collect();
        prop_assert_eq!(looks, want);
    }

    /// Turns add, a whole one is none, and a quarter takes what points up to the right, as a clock's hand goes.
    #[test]
    fn turns_add(a in -2.0f32..2.0, b in -2.0f32..2.0, x in -8.0f32..8.0, y in -8.0f32..8.0) {
        let at = Point { x, y };
        let near = |p: Point, q: Point| (p.x - q.x).abs() < 1e-3 && (p.y - q.y).abs() < 1e-3;
        let both = Affine::turn(a).then(Affine::turn(b)).apply(at);
        prop_assert!(near(both, Affine::turn(a + b).apply(at)));
        prop_assert!(near(Affine::turn(1.0).apply(at), at));
        let (up, right) = (Point { x: 0.0, y: -1.0 }, Point { x: 1.0, y: 0.0 });
        prop_assert!(near(Affine::turn(0.25).apply(up), right));
    }
}
