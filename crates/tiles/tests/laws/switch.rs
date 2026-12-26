//! Workspaces keep their names, and an address pressed outside every page stays in the one in
//! focus.

use proptest::prelude::*;
use tiles::{Node, arrange};

use super::laws::cases;
use super::page::Pg;
use super::runs::{run, states};

fn names(home: &Node<Pg>) -> Vec<Pg> {
    home.parts().map(|p| p.tree.focused().clone()).collect()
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
}
