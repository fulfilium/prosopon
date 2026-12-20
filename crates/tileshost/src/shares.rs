//! The shares a person set at dividers, which the address does not carry.

use tiles::{Act, Id, Leaf, Node, Page, Share, Tiles, Tree};

/// Rows of shares a resize left, each drawn on every node whose children are of its kinds, so the
/// pinned leaf docked beside them or not changes nothing a person set; the share of the child that
/// holds the pinned leaf is kept beside them.
#[derive(Debug, Clone)]
pub struct Shares<K> {
    rows: Vec<Row<K>>,
}

#[derive(Debug, Clone)]
struct Row<K> {
    kinds: Vec<K>,
    free: Vec<Share>,
    pinned: Option<Share>,
}

impl<K> Default for Shares<K> {
    fn default() -> Shares<K> {
        Shares { rows: Vec::new() }
    }
}

impl<K: Copy + Eq> Shares<K> {
    /// The tree with the rows of shares set so far.
    #[must_use]
    pub fn shown<P: Page<Kind = K>>(&self, tiles: &Tiles<P>) -> Tiles<P> {
        tiles.clone().reshared(&|n: &Node<Leaf<P>>| {
            let (kinds, _, _) = split(n);
            let r = self.rows.iter().find(|r| r.kinds == kinds)?;
            let mut free = r.free.iter();
            n.parts()
                .map(|p| {
                    if p.holds_pinned() {
                        Some(r.pinned.unwrap_or(p.share))
                    } else {
                        free.next().copied()
                    }
                })
                .collect()
        })
    }

    /// The divider between the tiles keyed `before` and `after` set to shares of these weights:
    /// the two children beside it take them, and every other child of their node keeps its share.
    /// The row that leaves is what is kept, so a later resize of another divider of the row starts
    /// from the row as it stands. A weight above the policy's steps, a key that names no tile and
    /// two tiles that are not neighbours change nothing.
    pub fn set<P: Page<Kind = K>>(
        &mut self,
        tiles: &Tiles<P>,
        before: u64,
        after: u64,
        weights: [u32; 2],
    ) {
        let steps = tiles.policy().steps();
        let share = |w: u32| {
            u8::try_from(w)
                .ok()
                .and_then(Share::of)
                .filter(|s| *s <= steps)
        };
        let (Some(b), Some(a), Some(wb), Some(wa)) = (
            tiles.by_key(before),
            tiles.by_key(after),
            share(weights[0]),
            share(weights[1]),
        ) else {
            return;
        };
        let acted = tiles::act(
            self.shown(tiles),
            Act::Resize {
                before: b,
                after: a,
                shares: [wb, wa],
            },
        );
        if let Some(row) = row(acted.root(), b, a) {
            let (kinds, free, pinned) = split(row);
            let kept = self
                .rows
                .iter()
                .position(|r| r.kinds == kinds)
                .map(|i| self.rows.remove(i));
            self.rows.push(Row {
                kinds,
                free,
                pinned: pinned.or(kept.and_then(|r| r.pinned)),
            });
        }
    }
}

/// A node's free children by the kind of the leaf each shows, their shares, and the share of the
/// child that holds the pinned leaf.
fn split<P: Page>(n: &Node<Leaf<P>>) -> (Vec<P::Kind>, Vec<Share>, Option<Share>) {
    let (pinned, free): (Vec<_>, Vec<_>) = n.parts().partition(|p| p.holds_pinned());
    (
        free.iter()
            .map(|p| p.tree.focused().page().kind())
            .collect(),
        free.iter().map(|p| p.share).collect(),
        pinned.first().map(|p| p.share),
    )
}

/// The node whose child holding `before` stands right before its child holding `after`.
fn row<P>(n: &Node<Leaf<P>>, before: Id, after: Id) -> Option<&Node<Leaf<P>>> {
    let holds = |id: Id| {
        n.parts()
            .position(|p| p.tree.leaves().iter().any(|l| l.id() == id))
    };
    match (holds(before), holds(after)) {
        (Some(i), Some(j)) if j == i + 1 => Some(n),
        (Some(i), Some(j)) if i == j => n.parts().nth(i).and_then(|p| match &p.tree {
            Tree::Node(c) => row(c, before, after),
            Tree::Leaf(_) => None,
        }),
        (Some(_) | None, Some(_) | None) => None,
    }
}
