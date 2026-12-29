//! The laws of a docked page: `Hold` and `Release` keep the focus and undo each other, a held page
//! changes no act of a person's, and an open from it is the open from the page before it.

use proptest::prelude::*;
use tiles::{Act, Id, Leaf, Page, Pane, Panes, Pin, Place, Tabs, Tiles, Tree, act, follow};

use super::check::{Part, pages, shape, unlined};
use super::page::{Kind, Pg, pg};
use super::runs::{Made, apply, dir, place, run, slide, states};

/// The pages of the tree without the leaf `gone`: the pane before it has its room, or the pane
/// after it where it is the first, and a row left with one pane is that pane, a part of the row
/// around it where the two run along one axis. What `Release` must give, read apart from it.
pub(super) fn without(t: &Tiles<Pg>, gone: Id) -> Tabs<Tree<Pg>> {
    let left = |w| less(Part::of(w), gone).expect("a workspace keeps a page");
    let all: Vec<_> = t.root().iter().map(left).collect();
    super::runs::tabs(all, |_| t.root().index())
}

fn less(part: Part<'_>, gone: Id) -> Option<Tree<Pg>> {
    let row = match part {
        Part::Leaf(l) => return (l.id() != gone).then(|| Tree::Leaf(l.page().clone())),
        Part::Row(row) => row,
    };
    // Each pane with the line before it; the first has none.
    let mut left: Vec<(Option<Place>, Pane<Pg>)> = Vec::new();
    let mut at = 0;
    let starts = std::iter::once(None).chain(row.panes.lines().map(Some));
    for (i, (part, start)) in row.parts().into_iter().zip(starts).enumerate() {
        let first = left.len();
        let start = start.filter(|_| first > 0);
        let mut inner = 0;
        match less(part, gone) {
            None => continue,
            Some(Tree::Leaf(p)) => left.push((start, Pane::Leaf(p))),
            Some(Tree::Row(axis, panes)) if axis == row.axis => {
                inner = panes.index();
                let starts = std::iter::once(start).chain(panes.lines().map(Some));
                left.extend(starts.zip(panes.panes().cloned()));
            }
            Some(Tree::Row(_, panes)) => left.push((start, Pane::Cross(Box::new(panes)))),
        }
        if i == row.panes.index() {
            at = first + inner;
        }
    }
    let mut rest = Vec::new();
    let mut left = left.into_iter();
    let (_, first) = left.next()?;
    rest.extend(left.map(|(start, p)| (start.expect("a line before it"), p)));
    if rest.is_empty() {
        return Some(match first {
            Pane::Leaf(p) => Tree::Leaf(p),
            Pane::Cross(panes) => Tree::Row(super::check::other(row.axis), *panes),
        });
    }
    let second = rest.remove(0);
    Some(Tree::Row(row.axis, Panes::new(first, second, rest, at)))
}

fn workspace(t: &Tiles<Pg>) -> Vec<&Leaf<Pg>> {
    t.root().focus.leaves()
}

/// The focused workspace's pinned end, if it has one.
pub(super) fn end(t: &Tiles<Pg>) -> Option<&Leaf<Pg>> {
    workspace(t)
        .into_iter()
        .last()
        .filter(|l| l.page().pin() == Pin::Pinned)
}

pub(super) fn side() -> impl Strategy<Value = Pg> {
    (0u8..4).prop_map(|n| pg(Kind::Side, n))
}

/// A person's act from a free leaf of the focused workspace: any page but a pinned one, and any
/// leaf focused and any line moved by its place.
#[derive(Debug, Clone)]
enum Person {
    Open(Pg),
    Follow(Pg),
    Close,
    Below(Pg),
    Focus(prop::sample::Index),
    Move(tiles::Dir),
    Slide(prop::sample::Index, Place),
}

fn person() -> impl Strategy<Value = Person> {
    let free = (
        prop_oneof![Just(Kind::List), Just(Kind::Column), Just(Kind::Slide)],
        0u8..4,
    )
        .prop_map(|(k, n)| pg(k, n));
    prop_oneof![
        2 => free.clone().prop_map(Person::Open),
        2 => free.clone().prop_map(Person::Follow),
        2 => Just(Person::Close),
        1 => free.prop_map(Person::Below),
        2 => any::<prop::sample::Index>().prop_map(Person::Focus),
        1 => dir().prop_map(Person::Move),
        2 => (any::<prop::sample::Index>(), place()).prop_map(|(i, p)| Person::Slide(i, p)),
    ]
}

/// The act on `t`, naming a leaf of `t` by its place among every leaf but `docked`.
fn the_act(t: &Tiles<Pg>, p: &Person, docked: Option<Id>) -> Made {
    let ids: Vec<Id> = t
        .root()
        .iter()
        .flat_map(Tree::leaves)
        .map(Leaf::id)
        .filter(|id| Some(*id) != docked)
        .collect();
    Made::Act(match p {
        Person::Follow(q) => return Made::Follow(q.clone()),
        Person::Open(q) => Act::Open(q.clone()),
        Person::Close => Act::Close,
        Person::Below(q) => Act::Below(q.clone()),
        Person::Focus(i) => Act::Focus(ids[i.index(ids.len())]),
        Person::Move(d) => Act::Move(*d),
        Person::Slide(i, to) => slide(t, *i, *to, docked),
    })
}

proptest! {
    #![proptest_config(super::laws::cases(256))]

    /// `Hold` and `Release` never move the focus. Held, a pinned page is the focused workspace's
    /// end unless a pinned end there has the focus; released, every workspace's pinned end is gone
    /// but the focused leaf and a workspace's only leaf. Both are idempotent.
    #[test]
    fn hold_and_release_keep_the_focus((home, _m, first, steps) in run(), p in side()) {
        for (_, _, t, _) in states(home, first, &steps) {
            let (held, released) = (act(t.clone(), Act::Hold(p.clone())), act(t.clone(), Act::Release));
            prop_assert_eq!(held.focused().id(), t.focused().id());
            prop_assert_eq!(released.focused().id(), t.focused().id());
            let here = t.root().index();
            for (i, ((w, h), r)) in t.root().iter().zip(held.root().iter()).zip(released.root().iter()).enumerate() {
                // A pinned end that is its workspace's focused leaf is the person's, in every
                // workspace.
                let ends = |w: &Tree<Leaf<Pg>>| w.leaves().last().filter(|l| l.page().pin() == Pin::Pinned).map(|l| l.id());
                let persons = ends(w).is_some_and(|e| e == w.focused().id());
                if persons {
                    prop_assert_eq!(h, w);
                    prop_assert_eq!(r, w);
                    continue;
                }
                prop_assert!(ends(r).is_none(), "released, workspace {} keeps no pinned end", i);
                if i == here {
                    prop_assert_eq!(ends(h).and_then(|e| held.page(e)), Some(&p));
                } else {
                    prop_assert!(ends(h).is_none(), "held, one page is docked");
                }
            }
            prop_assert_eq!(&act(held.clone(), Act::Hold(p.clone())), &held);
            prop_assert_eq!(&act(released.clone(), Act::Release), &released);
            prop_assert_eq!(held.check(), Ok(()));
            prop_assert_eq!(released.check(), Ok(()));
        }
    }

    /// A host's held page is not one the person opened: a follow of it focuses it and opens its
    /// chain, the same pages beside it as where no page is held.
    #[test]
    fn a_follow_of_the_held_page_is_the_follow_where_none_is_held((home, _m, first, steps) in run(), p in side()) {
        for (_, _, t, _) in states(home, first, &steps) {
            if end(&t).is_some() {
                continue;
            }
            let held = follow(act(t.clone(), Act::Hold(p.clone())), p.clone());
            let none = follow(act(t, Act::Release), p.clone());
            prop_assert_eq!(held.focused().page(), &p);
            prop_assert_eq!(none.focused().page(), &p);
            let beside = |t: &Tiles<Pg>| without(t, t.focused().id());
            prop_assert_eq!(unlined(beside(&held)), unlined(beside(&none)));
        }
    }

    /// `Below` of a pinned page is `Open` of it: one page, docked at the end, and no chain.
    #[test]
    fn below_of_a_pinned_page_is_its_open((home, _m, first, steps) in run(), p in side()) {
        for (_, _, t, _) in states(home, first, &steps) {
            prop_assert_eq!(act(t.clone(), Act::Below(p.clone())), act(t, Act::Open(p.clone())));
        }
    }

    /// `Release` after `Hold` is `Release`: the held page goes and nothing else moves, ids and
    /// lines and every row's focus, whatever the workspace's shape: a leaf, a row down, a row
    /// across.
    #[test]
    fn release_after_hold_gives_the_tree_back((home, _m, first, steps) in run(), p in side()) {
        for (_, _, t, _) in states(home, first, &steps) {
            if end(&t).is_some() {
                continue;
            }
            let back = act(act(t.clone(), Act::Hold(p.clone())), Act::Release);
            let released = act(t.clone(), Act::Release);
            prop_assert_eq!(back.root(), released.root());
        }
    }

    /// Close of a workspace's last free leaf changes nothing, a held page beside it or not.
    #[test]
    fn close_of_a_workspaces_last_free_leaf_is_the_identity((home, _m, first, steps) in run(), p in side()) {
        for (_, _, t, _) in states(home, first, &steps) {
            for t in [t.clone(), act(t, Act::Hold(p.clone()))] {
                let free = workspace(&t).iter().filter(|l| l.page().pin() == Pin::Free).count();
                if free == 1 && t.focused().page().pin() == Pin::Free {
                    prop_assert_eq!(&act(t.clone(), Act::Close), &t);
                }
            }
        }
    }

    /// An open, a follow, or a `Below`, of a page the workspace does not show, from a pinned leaf,
    /// is the same act from the free leaf before it: the leaf the pane before it is focused on. A
    /// page shown is focused, and nothing else moves (`an_open_of_a_page_shown_focuses_it`).
    #[test]
    fn an_open_from_a_pinned_leaf_is_the_open_from_the_leaf_before_it(
        (home, _m, first, steps) in run(),
        p in super::runs::page(),
        how in 0u8..3,
    ) {
        for (_, _, t, _) in states(home, first, &steps) {
            let Some(e) = end(&t).map(Leaf::id) else { continue };
            if workspace(&t).iter().any(|l| *l.page() == p) {
                continue;
            }
            let on = act(t.clone(), Act::Focus(e));
            let Some(before) = before_end(&on) else { continue };
            let from = act(t.clone(), Act::Focus(before));
            let a = match how {
                0 => Made::Act(Act::Below(p.clone())),
                1 => Made::Act(Act::Open(p.clone())),
                _ => Made::Follow(p.clone()),
            };
            prop_assert_eq!(pages(&apply(on, a.clone())), pages(&apply(from, a)));
        }
    }
}

/// The leaf the pane before the focused workspace's end is focused on, where the end has a pane
/// before it in its row.
pub(super) fn before_end(t: &Tiles<Pg>) -> Option<Id> {
    let mut part = Part::of(&t.root().focus);
    while let Part::Row(row) = part {
        let parts = row.parts();
        let last = parts.len() - 1;
        if let Part::Leaf(_) = parts[last] {
            let before = row.panes.panes().nth(last - 1);
            return before.map(|p| p.focused().id());
        }
        part = parts[last];
    }
    None
}

/// Erasure: a page held at the end of the workspace a person acts in changes none of their acts.
/// Any act from a free leaf, `Close` among them, the held page then taken away, gives the tree
/// the same act gives without it, the policy's `most` among the rules it reads. A line that opens
/// divides the pane there is, which is smaller beside a held page, so where the new lines stand is
/// not compared. The law reaches its comparison in at least half its runs.
#[test]
fn a_held_page_changes_no_act_of_a_person() {
    let config = super::laws::cases(256);
    let total = config.cases;
    let mut runner = proptest::test_runner::TestRunner::new(config);
    let (reached, acted) = (std::cell::Cell::new(0u32), std::cell::Cell::new(0u32));
    let result = runner.run(
        &(run(), side(), prop::collection::vec(person(), 1..6)),
        |((home, _m, first, steps), p, acts)| {
            let mut any = false;
            for (_, _, t, _) in states(home, first, &steps) {
                if end(&t).is_some() || t.focused().page().pin() == Pin::Pinned {
                    continue;
                }
                any = true;
                let held = act(t.clone(), Act::Hold(p.clone()));
                let Some(docked) = end(&held).map(Leaf::id) else {
                    return Err(TestCaseError::fail("a held page stands at the end"));
                };
                // `Hold` lets every other workspace's pinned end go, as `Release` does.
                let (mut with, mut bare) = (held, act(t.clone(), Act::Release));
                for a in &acts {
                    let (aw, ab) = (the_act(&with, a, Some(docked)), the_act(&bare, a, None));
                    with = apply(with, aw);
                    bare = apply(bare, ab);
                    acted.set(acted.get() + 1);
                    prop_assert_eq!(
                        unlined(without(&with, docked)),
                        shape(&bare),
                        "after {:?}",
                        a
                    );
                    let free = with
                        .root()
                        .focus
                        .leaves()
                        .iter()
                        .filter(|l| l.page().pin() == Pin::Free)
                        .count();
                    prop_assert!(free <= usize::from(with.policy().most().get()));
                }
            }
            if any {
                reached.set(reached.get() + 1);
            }
            Ok(())
        },
    );
    result.expect("a held page changes no act of a person");
    eprintln!(
        "a held page: {} of {total} runs compared, {} acts",
        reached.get(),
        acted.get()
    );
    assert!(reached.get() * 2 >= total, "{} of {total}", reached.get());
}
