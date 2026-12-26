//! Workspaces keep their names, and an address pressed outside every page stays in the one in
//! focus.

use proptest::prelude::*;
use tiles::{Act, Address, Fit, Leaf, Node, Tiles, act, arrange, follow, go, print, switch};

use super::laws::cases;
use super::page::Pg;
use super::runs::{page, run, states};

fn names(home: &Node<Pg>) -> Vec<Pg> {
    home.parts().map(|p| p.tree.focused().clone()).collect()
}

/// What each workspace shows, in the root's order.
fn shown(tiles: &Tiles<Pg>) -> Vec<Vec<Pg>> {
    let pages = |leaves: Vec<&Leaf<Pg>>| leaves.into_iter().map(|l| l.page().clone()).collect();
    tiles
        .root()
        .parts()
        .map(|p| pages(p.tree.leaves()))
        .collect()
}

proptest! {
    #![proptest_config(cases(256))]

    /// The root's crumbs are the workspaces' declared homes in every state of a run, each naming
    /// the leaf its workspace focuses.
    #[test]
    fn a_workspace_keeps_its_name((home, m, first, steps) in run()) {
        let named = names(&home.0);
        for (_, _, t, at) in states(home.clone(), first, &steps) {
            for row in arrange(&t, at, &m).rows.into_iter().filter(|r| r.node.is_empty()) {
                let crumbs: Vec<_> = row.shown.into_iter().chain(row.more).collect();
                let pages: Vec<Pg> = crumbs.iter().map(|c| c.page.clone()).collect();
                prop_assert_eq!(pages, named.clone());
                let focused: Vec<_> = t.root().parts().map(|p| p.tree.focused().id()).collect();
                prop_assert_eq!(crumbs.iter().map(|c| c.to).collect::<Vec<_>>(), focused);
            }
        }
    }

    /// A switch to another workspace changes what no workspace shows, and one to the focused
    /// workspace puts it alone back at its home. The second of two switches decides the focus.
    #[test]
    fn a_switch_leaves_every_other_workspace((home, _m, first, steps) in run()) {
        let named = names(&home.0);
        let start = Tiles::new(home.0.clone(), home.1).expect("a generated home is well formed");
        let declared = shown(&start);
        for (_, _, t, _) in states(home.clone(), first, &steps) {
            for (i, name) in named.iter().enumerate() {
                let to = switch(&t, name).expect("a workspace's home");
                prop_assert_eq!(to.check(), Ok(()));
                prop_assert_eq!(to.root().index(), i);
                let mut left = shown(&t);
                if i == t.root().index() {
                    left[i].clone_from(&declared[i]);
                } else {
                    for other in named.iter().filter(|n| *n != name && **n != t.workspace()) {
                        let by = switch(&t, other).expect("a workspace's home");
                        let two = switch(&by, name).expect("a workspace's home");
                        prop_assert_eq!(print(&two), print(&to));
                    }
                }
                prop_assert_eq!(shown(&to), left);
            }
        }
    }

    /// `go` switches on a workspace's home and follows any other page in the focused workspace; a
    /// string that names no page moves nothing.
    #[test]
    fn a_page_asked_for_is_a_switch_or_followed((home, _m, first, steps) in run(), p in page()) {
        for (_, _, t, _) in states(home.clone(), first, &steps) {
            let to = switch(&t, &p).unwrap_or_else(|| follow(t.clone(), p.clone()));
            prop_assert_eq!(print(&go(&p.print(), &t)), print(&to));
            prop_assert_eq!(go("no page", &t), t);
        }
    }

    /// The address a crumb leads by (`tileshost::draw`: the crumb's leaf focused, and what is held
    /// let go) leads, pressed, to the tree it was printed from, whichever leaf the crumb names that a
    /// person can press: of tabs one in the workspace in focus, the only one drawn, and of a root
    /// that fits any.
    #[test]
    fn a_crumbs_address_leads_where_it_was_printed_from((home, _m, first, steps) in run()) {
        let address = |t: Tiles<Pg>| print(&act(t, Act::Release));
        for (_, _, t, _) in states(home.clone(), first, &steps) {
            let drawn = |i: &usize| t.root().fit == Fit::Fits || *i == t.root().index();
            let parts = t.root().parts().enumerate().filter(|(i, _)| drawn(i));
            for leaf in parts.flat_map(|(_, p)| p.tree.leaves()) {
                let printed = address(act(t.clone(), Act::Focus(leaf.id())));
                prop_assert_eq!(address(go(&printed, &t)), printed);
            }
        }
    }
}
