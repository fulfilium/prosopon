//! The address: the desk's print, which `parse` reads back as the same panes. It says which pages are
//! beside which, and not where the lines between them stand, nor where you were in an application
//! that no pane shows: those are the reader's (`parse`).
//!
//! ```text
//! address := head [ "~" tree ]                  (head: the focused page's print)
//! tree    := path | row
//! row     := axis "(" part ("," part)+ ")"      (a row in a row has the other axis)
//! path    := page | ">" "(" [focus] page ("," [focus] page)+ ")"
//! part    := [focus] tree
//! axis    := "|" (across) | "-" (down)
//! focus   := "'"             (the part in focus of a row or a path that does not hold "*")
//! page    := "*" | the page's print, escaped (`escape`)
//! ```
//!
//! `*` is the page in focus, whose print is the head; it appears once. The part that holds it is the
//! one in focus; in a row or a path without it, the one marked `'`, or the first.

use super::Desk;
use super::escape::{escape, unescape};
use super::form;
use super::home::application;
use super::leaf::Leaf;
use super::open::{link, open};
use super::opening::lined;
use super::page::Address;
use super::panes::{Axis, Pane, Panes};
use super::path::Path;
use super::place::Place;
use super::tree::Tree;

/// The bare head where `parse` reads it as these panes: one pane, whose path is the page's `home`
/// chain. The whole tree otherwise.
#[must_use]
pub fn print<P: Address>(desk: &Desk<P>) -> String {
    let head = desk.focused().page().print();
    let pages = |desk: &Desk<P>| desk.panes.map(&page).unlined();
    if pages(&parse(&head, desk)) == pages(desk) {
        return head;
    }
    let tree = match desk.panes.map(&page) {
        Tree::Path(path) => print_path(&path, Star::Within),
        Tree::Row(axis, row) => print_row(&row, axis, Star::Within),
    };
    format!("{head}~{tree}")
}

/// Total, and the inverse of `print`: `parse(&print(&d), &d)` is `d`. A page that `desk` has in the
/// path of the same application, on a pane or kept, has the id it has there; any other has a fresh
/// one. It answers only well-formed desks (`Desk::check`). A tree that
/// is malformed, or not well formed, reads as the whole string's page if the page reads it, else as
/// its head alone. A page alone is one pane, whose path is the page's `home` chain. A string that
/// names no page leaves the desk as it is.
///
/// The lines, and what is kept of each application that no pane shows, are those of `desk`. A row
/// that stands where one with as many lines along the same axis stands in `desk` has that row's; in
/// any other row, and in a path, a line has the place of one that stood between the same two, else
/// after the same one, else before the same one; the rest open as an act would open them. An
/// application that this takes off the panes is kept as you left it.
#[must_use]
pub fn parse<P: Address>(s: &str, desk: &Desk<P>) -> Desk<P> {
    let chain = |named: P| {
        let one = Desk::new(&named, desk.policy);
        link(one, named).panes.map(&page)
    };
    match tree(s, desk).or_else(|| alone(s).map(chain)) {
        Some(tree) => shown(&tree, desk),
        None => desk.clone(),
    }
}

/// `s` asked for by a press outside every page of the desk. A tree reads as `parse` reads it. An
/// application's first page opens it (`open`), and any other page is a link from the page in focus
/// (`Act::Link`). A string that names no page leaves the desk as it is.
#[must_use]
pub fn go<P: Address>(s: &str, desk: &Desk<P>) -> Desk<P> {
    if let Some(tree) = tree(s, desk) {
        return shown(&tree, desk);
    }
    match alone(s) {
        Some(first) if application(&first) == first => open(desk.clone(), &first),
        Some(page) => link(desk.clone(), page),
        None => desk.clone(),
    }
}

/// `desk` with the panes `tree`, whose lines say nothing.
fn shown<P: Address>(tree: &Tree<P>, desk: &Desk<P>) -> Desk<P> {
    let paths = || desk.panes.paths().into_iter().chain(&desk.left);
    let read = desk.grow(tree, &|path, page| {
        let app = application(path.first());
        let stood = paths().find(|path| application(path.first().page()) == app)?;
        stood
            .pages()
            .into_iter()
            .find(|l| l.page() == page)
            .cloned()
    });
    let left = desk.left.iter().chain(desk.panes.paths());
    let left = left.filter(|path| read.shows(path.first().page()).is_none());
    Desk {
        left: left.cloned().collect(),
        panes: lined(&desk.habits, read.panes, &desk.panes, &desk.left),
        ..read
    }
}

/// `s` parted at its last `~`: the head, and what follows it.
fn halves(s: &str) -> (&str, Option<&str>) {
    match s.rsplit_once('~') {
        Some((head, tail)) => (head, Some(tail)),
        None => (s, None),
    }
}

/// The tree `s` says.
fn tree<P: Address>(s: &str, desk: &Desk<P>) -> Option<Tree<P>> {
    let (head, tail) = halves(s);
    let focused = P::parse(head)?;
    let most = desk.policy.bound();
    let mut r = Reader {
        s: tail?.as_bytes(),
        i: 0,
        panes: 1,
        most,
    };
    let (axis, pane, stars) = r.pane(&focused, None)?;
    let tree = Tree::of(axis, pane);
    let read_whole = r.i == r.s.len() && stars == 1;
    let formed = form::check(&tree, &[], &|page| page, most).is_ok();
    (read_whole && formed).then_some(tree)
}

/// The page named by a string that says no tree: the whole of it, else its head.
fn alone<P: Address>(s: &str) -> Option<P> {
    let (head, tail) = halves(s);
    // A tail that starts as a tree does is one, damaged; any other `~` is the page's own.
    let damaged = tail.is_some_and(|t| t.starts_with(['|', '-', '>']));
    let whole = if damaged { None } else { P::parse(s) };
    whole.or_else(|| P::parse(head))
}

fn page<P: Address>(leaf: &Leaf<P>) -> P {
    leaf.page().clone()
}

/// Whether what is printed holds the page in focus.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Star {
    Within,
    Elsewhere,
}

fn print_path<P: Address>(path: &Path<P>, star: Star) -> String {
    match path {
        Path::One(page) => print_page(page, star),
        Path::Row(row) => format!(">{}", print_parts(row, star, print_page)),
    }
}

fn print_page<P: Address>(page: &P, star: Star) -> String {
    match star {
        Star::Within => "*".to_owned(),
        Star::Elsewhere => escape(&page.print()),
    }
}

fn print_row<P: Address>(row: &Panes<Pane<P>>, axis: Axis, star: Star) -> String {
    let mark = match axis {
        Axis::Across => '|',
        Axis::Down => '-',
    };
    let parts = print_parts(row, star, |pane, star| match pane {
        Pane::Path(path) => print_path(path, star),
        Pane::Cross(row) => print_row(row, axis.other(), star),
    });
    format!("{mark}{parts}")
}

fn print_parts<T>(row: &Panes<T>, star: Star, print: impl Fn(&T, Star) -> String) -> String {
    let parts = row.panes().enumerate().map(|(i, part)| {
        let focused = i == row.index();
        let star = if focused { star } else { Star::Elsewhere };
        // The first part is the one in focus where none is marked.
        let mark = focused && star == Star::Elsewhere && i > 0;
        format!("{}{}", if mark { "'" } else { "" }, print(part, star))
    });
    format!("({})", parts.collect::<Vec<_>>().join(","))
}

/// A reader of the tree's print. `panes` is the least number of panes the desk being read will hold:
/// each row holds two or more, so entering one adds a pane, and so does each part after its second.
/// A read stops the moment it would pass `most`, so the nesting it reads is less than `most` rows
/// deep, whatever the string.
struct Reader<'s> {
    s: &'s [u8],
    i: usize,
    panes: usize,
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

    /// One more pane the desk will hold; `None` past `most`.
    fn slot(&mut self) -> Option<()> {
        self.panes += 1;
        (self.panes <= self.most).then_some(())
    }

    /// Two parts or more, each read by `part` from its place, and how many `*` they hold. Their lines
    /// are all at the start: an address says nothing of them.
    fn list<T>(
        &mut self,
        mut part: impl FnMut(&mut Self, usize) -> Option<(T, usize)>,
    ) -> Option<(Panes<T>, usize)> {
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
        let mut parts = parts.into_iter();
        let (first, second) = (parts.next()?, parts.next()?);
        let rest = parts.map(|p| (Place::START, p)).collect();
        Some((Panes::new(first, (Place::START, second), rest, focus), all))
    }

    /// A path, or a row and the axis it runs along, which is not that of the row `around` it; and how
    /// many `*` it holds.
    fn pane<P: Address>(
        &mut self,
        head: &P,
        around: Option<Axis>,
    ) -> Option<(Axis, Pane<P>, usize)> {
        let axis = match self.peek()? {
            b'>' => {
                self.i += 1;
                let most = self.most;
                let (pages, stars) =
                    self.list(|r, i| if i < most { r.page(head) } else { None })?;
                return Some((Axis::Across, Pane::Path(Path::Row(pages)), stars));
            }
            b'|' => Axis::Across,
            b'-' => Axis::Down,
            _ => {
                let (page, stars) = self.page(head)?;
                return Some((Axis::Across, Pane::Path(Path::One(page)), stars));
            }
        };
        if around == Some(axis) {
            return None;
        }
        self.i += 1;
        self.slot()?;
        let (row, stars) = self.list(|r, i| {
            if i >= 2 {
                r.slot()?;
            }
            let (_, pane, stars) = r.pane(head, Some(axis))?;
            Some((pane, stars))
        })?;
        Some((axis, Pane::Cross(Box::new(row)), stars))
    }

    fn page<P: Address>(&mut self, head: &P) -> Option<(P, usize)> {
        if self.take(b'*') {
            return Some((head.clone(), 1));
        }
        let start = self.i;
        while !matches!(self.peek(), None | Some(b',' | b')' | b'(')) {
            self.i += 1;
        }
        let text = std::str::from_utf8(self.s.get(start..self.i)?).ok()?;
        let page = (!text.is_empty()).then(|| unescape(text))??;
        Some((P::parse(&page)?, 0))
    }
}
