//! The address: the tree's print, which `parse` reads back as the same tree. It says which pages
//! are beside which, and not where the lines between them stand: those are the reader's (`parse`).
//!
//! ```text
//! address := head [ "~" root ]   (head: the focused page's print)
//! root    := "|!(" part ("," part)* ")"         (the workspaces)
//! row     := axis "(" part ("," part)+ ")"
//! part    := [focus] tree
//! tree    := "*" | leaf | row | ""              (a row in a row has the other axis)
//! axis    := "|" (across) | "-" (down)
//! focus   := "'"                      (a row's focused pane, off the path to "*")
//! leaf    := the page's print, escaped (`escape`)
//! ```
//!
//! `*` is the focused leaf, whose print is the head; it appears once. On its path a row's focused
//! pane is the part that holds it; off it, the part marked `'`, or the first. A workspace
//! equal to its declared home, but for its lines, prints as `""`.

use super::Tiles;
use super::escape::{escape, unescape};
use super::form;
use super::home::{follow, homes};
use super::leaf::Leaf;
use super::opening::lined;
use super::page::{Address, Page, Pin};
use super::panes::{Axis, Pane, Panes};
use super::place::Place;
use super::switch::switch;
use super::tabs::Tabs;
use super::tree::Tree;

/// The bare head where both `parse` and `go` read the head as these tiles: the workspace's home, or
/// the page's `home` chain opened from it. The whole tree otherwise. A pinned page with a chain is
/// never bare: `follow` of it opens the rest of the chain after a focused leaf that is on it, so a
/// press of the bare page from such a focus can open more than the tree it was printed from holds.
#[must_use]
pub fn print<P: Address>(tiles: &Tiles<P>) -> String {
    let page = tiles.focused().page();
    let head = page.print();
    if (page.pin() == Pin::Free || homes(page).is_empty())
        && same(&parse(&head, tiles), tiles)
        && same(&go(&head, tiles), tiles)
    {
        return head;
    }
    format!("{head}~{}", root(tiles))
}

/// Total, and the inverse of `print`: `parse(&print(&t), &t)` is `t`, its lines included. It
/// answers only well-formed tiles (`Tiles::check`). A tree
/// that is malformed, or not well formed, reads as the whole string's page if the page reads it,
/// else as its head alone; a head the page cannot read gives the declared home. A head alone is
/// its page's workspace focused, at the end of the page's `home` chain, and the page opened from
/// it (`follow` opens the chain). Every id is minted fresh, after those of `tiles`: a host that
/// keeps a live tile across an address matches the pages itself.
///
/// The lines are those of `tiles`. A row that stands where one with as many lines along the same
/// axis stands in `tiles` has that row's; in any other, a line has the place of one that stands
/// after the same page, else before the same page; the rest open as an act would open them. An
/// address that leaves out a workspace's pinned end keeps the lines between the other pages, and
/// where the pinned end's line stood is kept for the next one of its kind (`Act::Release`).
#[must_use]
pub fn parse<P: Address>(s: &str, tiles: &Tiles<P>) -> Tiles<P> {
    let read = match read(s, tiles) {
        Read::Tree(tiles) => tiles,
        Read::Page(page) => alone(tiles, page),
        Read::Nothing => tiles.grow(&tiles.home),
    };
    lined(read, tiles)
}

/// `s` asked for by a press outside every page of these tiles. A tree reads as `parse` reads it,
/// every workspace with it. A workspace's home is a `switch` to that workspace, which puts the
/// focused one back to its home. Any other page is followed from the focused one (`follow`): where
/// the workspace shows it, it takes the focus, else it opens there. A string that names no page
/// leaves the tiles as they are.
#[must_use]
pub fn go<P: Address>(s: &str, tiles: &Tiles<P>) -> Tiles<P> {
    match read(s, tiles) {
        Read::Tree(read) => lined(read, tiles),
        Read::Page(page) => switch(tiles, &page).unwrap_or_else(|| follow(tiles.clone(), page)),
        Read::Nothing => tiles.clone(),
    }
}

/// What a string says.
enum Read<P: Page> {
    Tree(Tiles<P>),
    /// No tree: the page the whole string names, else its head.
    Page(P),
    Nothing,
}

fn read<P: Address>(s: &str, lineage: &Tiles<P>) -> Read<P> {
    let (head, tail) = match s.rfind('~') {
        Some(k) => (&s[..k], Some(&s[k + 1..])),
        None => (s, None),
    };
    let tree = tail.and_then(|tail| {
        let page = P::parse(head)?;
        let mut r = Reader {
            s: tail.as_bytes(),
            i: 0,
            slots: 0,
            most: lineage.policy.bound(),
        };
        let (root, stars) = r.root(&page, &lineage.home)?;
        let read_whole = r.i == r.s.len() && stars == 1;
        let formed = form::check(&root, &lineage.home, &Page::pin, lineage.policy.bound()).is_ok();
        (read_whole && formed).then_some(root)
    });
    // A tail that starts as a row does is a tree, damaged or not; any other `~` is the page's own.
    let a_tree = tail.is_some_and(|t| t.starts_with(['|', '-']));
    if let Some(root) = tree {
        return Read::Tree(lineage.grow(&root));
    }
    let whole = if a_tree { None } else { P::parse(s) };
    match whole.or_else(|| P::parse(head)) {
        Some(page) => Read::Page(page),
        None => Read::Nothing,
    }
}

/// A page with no tree around it: its workspace at the end of its `home` chain, every other at its
/// declared home, and the page opened from it.
fn alone<P: Address>(lineage: &Tiles<P>, page: P) -> Tiles<P> {
    let tiles = lineage.grow(&lineage.home);
    let home = homes(&page).pop().unwrap_or_else(|| page.clone());
    let at = tiles
        .root
        .iter()
        .position(|w| matches!(w, Tree::Leaf(l) if *l.page() == home));
    let tiles = match at {
        Some(i) => Tiles {
            root: tiles.root.select(i),
            ..tiles
        },
        None => tiles,
    };
    follow(tiles, page)
}

/// The same pages in the same rows, wherever the lines stand.
fn same<P: Address>(a: &Tiles<P>, b: &Tiles<P>) -> bool {
    let pages = |t: &Tiles<P>| t.root.clone().map(|_, tree| tree.map(&page).unlined());
    pages(a) == pages(b)
}

fn page<P: Page>(leaf: &Leaf<P>) -> P {
    leaf.page().clone()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Path {
    On,
    Off,
}

fn root<P: Address>(tiles: &Tiles<P>) -> String {
    let here = tiles.root.index();
    let workspaces = tiles.root.iter().zip(tiles.home.iter()).enumerate();
    let parts = workspaces.map(|(i, (tree, home))| {
        if i == here {
            return print_tree(&tree.map(&page), Path::On);
        }
        let text = print_tree(&tree.map(&page), Path::Off);
        let at_home = text == print_tree(home, Path::Off);
        if at_home { String::new() } else { text }
    });
    format!("|!({})", parts.collect::<Vec<_>>().join(","))
}

fn print_tree<P: Address>(tree: &Tree<P>, path: Path) -> String {
    match tree {
        Tree::Leaf(p) => print_leaf(p, path),
        Tree::Row(axis, row) => print_row(row, *axis, path),
    }
}

fn print_leaf<P: Address>(page: &P, path: Path) -> String {
    match path {
        Path::On => "*".to_owned(),
        Path::Off => escape(&page.print()),
    }
}

fn print_row<P: Address>(row: &Panes<P>, axis: Axis, path: Path) -> String {
    let parts = row.panes().enumerate().map(|(i, pane)| {
        let focused = i == row.index();
        let path = if focused { path } else { Path::Off };
        let text = match pane {
            Pane::Leaf(p) => print_leaf(p, path),
            Pane::Cross(c) => print_row(c, axis.other(), path),
        };
        // The first part is the focused one where none is marked.
        let mark = focused && path == Path::Off && i > 0;
        format!("{}{text}", if mark { "'" } else { "" })
    });
    let axis = match axis {
        Axis::Across => '|',
        Axis::Down => '-',
    };
    format!("{axis}({})", parts.collect::<Vec<_>>().join(","))
}

/// A reader of the tree's print. `slots` is the least number of leaves the workspace being read
/// will hold: each row holds two panes or more, so entering one adds a leaf, and so does each pane
/// after its second. A read stops the moment it would pass `most` and one pinned leaf, so the
/// nesting it reads is at most `most` rows deep, whatever the string.
struct Reader<'s> {
    s: &'s [u8],
    i: usize,
    slots: usize,
    most: usize,
}

impl Reader<'_> {
    fn peek(&self) -> Option<u8> {
        self.s.get(self.i).copied()
    }

    fn take(&mut self, b: u8) -> bool {
        let took = self.peek() == Some(b);
        if took {
            self.i += 1;
        }
        took
    }

    /// One more leaf the workspace will hold; `None` past `most` and a pinned one.
    fn slot(&mut self) -> Option<()> {
        self.slots += 1;
        (self.slots <= self.most.saturating_add(1)).then_some(())
    }

    /// The parts of a list, each read by `part` from its place, which one is in focus, and how many
    /// `*` they hold.
    fn list<T>(
        &mut self,
        mut part: impl FnMut(&mut Self, usize) -> Option<(T, usize)>,
    ) -> Option<(Vec<T>, usize, usize)> {
        if !self.take(b'(') {
            return None;
        }
        let (mut parts, mut starred, mut marked) = (Vec::new(), Vec::new(), Vec::new());
        let mut all = 0;
        loop {
            let i = parts.len();
            if self.take(b'\'') {
                marked.push(i);
            }
            let (read, stars) = part(self, i)?;
            if stars > 0 {
                starred.push(i);
            }
            all += stars;
            parts.push(read);
            if self.take(b')') {
                break;
            }
            if !self.take(b',') {
                return None;
            }
        }
        let focus = match (starred.as_slice(), marked.as_slice()) {
            ([], []) => 0,
            ([one], []) | ([], [one]) => *one,
            _ => return None,
        };
        Some((parts, focus, all))
    }

    /// The workspaces, no more of them than `home` has, and how many `*` they hold.
    fn root<P: Address>(
        &mut self,
        head: &P,
        home: &Tabs<Tree<P>>,
    ) -> Option<(Tabs<Tree<P>>, usize)> {
        if !(self.take(b'|') && self.take(b'!')) {
            return None;
        }
        let (parts, focus, stars) = self.list(|r, i| {
            let declared = home.iter().nth(i)?;
            r.slots = 1;
            if matches!(r.peek()?, b',' | b')') {
                return Some((declared.clone(), 0));
            }
            let (axis, pane, stars) = r.pane(head, None)?;
            Some((Tree::of(axis, pane), stars))
        })?;
        let mut parts = parts.into_iter();
        let first = parts.next()?;
        Some((Tabs::new(first, parts.collect(), focus), stars))
    }

    /// A leaf, or a row and the axis it runs along, which is not that of the row `around` it; and
    /// how many `*` it holds. Its lines are all at the start: an address says nothing of them.
    fn pane<P: Address>(
        &mut self,
        head: &P,
        around: Option<Axis>,
    ) -> Option<(Axis, Pane<P>, usize)> {
        let axis = match self.peek()? {
            b'*' => {
                self.i += 1;
                return Some((Axis::Across, Pane::Leaf(head.clone()), 1));
            }
            b'|' => Axis::Across,
            b'-' => Axis::Down,
            _ => {
                let start = self.i;
                while !matches!(self.peek(), None | Some(b',' | b')' | b'(')) {
                    self.i += 1;
                }
                let text = std::str::from_utf8(self.s.get(start..self.i)?).ok()?;
                let page = (!text.is_empty()).then(|| unescape(text))??;
                return Some((Axis::Across, Pane::Leaf(P::parse(&page)?), 0));
            }
        };
        if around == Some(axis) {
            return None;
        }
        self.i += 1;
        self.slot()?;
        let (panes, focus, stars) = self.list(|r, i| {
            if i >= 2 {
                r.slot()?;
            }
            let (_, pane, stars) = r.pane(head, Some(axis))?;
            Some((pane, stars))
        })?;
        let mut panes = panes.into_iter();
        let (first, second) = (panes.next()?, panes.next()?);
        let rest = panes.map(|p| (Place::START, p)).collect();
        let row = Panes::new(first, (Place::START, second), rest, focus);
        Some((axis, Pane::Cross(Box::new(row)), stars))
    }
}
