//! The address of a desktop: which pages are open in which window, which window stands beside which,
//! and the order of focus.
//!
//! ```text
//! address := page | page "~" tree                      the page in focus, as it prints itself
//! tree    := window | ("l" | "e") "~" tree "~" tree    a line, or one at its end
//! window  := order "." above "." below [ "." deepest ]
//! ```
//!
//! `order` counts from the window left longest ago. `above` and `below` say how many pages are open
//! over the window's focus and under it. `deepest` is the lowest of them, with every byte but a letter
//! or a digit as `_2F`; it is left out where it is the page in focus. Where a line stands is not said:
//! that is the reader's.

use super::desktop::{Desktop, Last, MOST, Pointer, Rank, Window};
use super::home::chain;
use super::once::same_set;
use super::page::Address;
use super::tree::{Line, Split, Tree};

/// What an address asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Asked<P: super::Page> {
    /// This page, on the desktop that is there (`Act::Open`).
    Page(P),
    /// This desktop in the place of the one that is there.
    Desktop(Desktop<P>),
}

/// The desktop's address. It holds only the page's own characters, letters, digits and `. _ ~`.
#[must_use]
pub fn print<P: Address>(desktop: &Desktop<P>) -> String {
    let mut words = vec![desktop.focused().print()];
    write(desktop, &desktop.tree, &mut words);
    words.join("~")
}

fn write<P: Address>(desktop: &Desktop<P>, tree: &Tree<Rank>, words: &mut Vec<String>) {
    let rank = match tree {
        Tree::Split(split) => {
            let line = match split.line {
                Line::Free | Line::Put(_) => "l",
                Line::End => "e",
            };
            words.push(line.to_owned());
            write(desktop, &split.first, words);
            write(desktop, &split.second, words);
            return;
        }
        Tree::Window(rank) => *rank,
    };
    let above = desktop.window(rank).above;
    let pages = desktop.pages(rank);
    let below = pages.len() - 1 - usize::from(above);
    let order = desktop.left.len() - usize::from(rank);
    let deepest = match pages.last() {
        Some(page) if page != desktop.focused() => format!(".{}", escape(&page.print())),
        Some(_) | None => String::new(),
    };
    words.push(format!("{order}.{above}.{below}{deepest}"));
}

/// What `address` asks for, read on the desktop `present`; `None` where it names no page. A tree that
/// is not one a desktop prints leaves its head: a request for that page.
///
/// `present` gives what an address does not say: where the lines stand, and what each list that is not
/// open points at. Where the two trees have one form each line has the place of the one that stands
/// there now. Else, of the windows that both have, it has that of the line between the same ones, and
/// one that has none is free.
#[must_use]
pub fn parse<P: Address>(address: &str, present: &Desktop<P>) -> Option<Asked<P>> {
    let (head, tree) = match address.split_once('~') {
        Some((head, tree)) => (head, Some(tree)),
        None => (address, None),
    };
    let head = P::parse(head)?;
    let desktop = tree.and_then(|tree| desktop(&head, tree, present));
    // What reads as a desktop but prints otherwise is no address.
    let desktop = desktop.filter(|d| print(d) == address);
    Some(desktop.map_or(Asked::Page(head), Asked::Desktop))
}

/// A window as it is read: its deepest page, and how many are open over the focus and under it.
struct Read<P> {
    order: usize,
    above: u8,
    below: usize,
    deepest: P,
}

fn desktop<P: Address>(head: &P, tree: &str, present: &Desktop<P>) -> Option<Desktop<P>> {
    let words: Vec<&str> = tree.split('~').collect();
    if words.len() > 2 * MOST - 1 {
        return None;
    }
    let mut windows: Vec<Read<P>> = Vec::new();
    let mut trees: Vec<Tree<usize>> = Vec::new();
    // From the end, both sides of a line are read before it.
    for word in words.into_iter().rev() {
        let line = match word {
            "l" => Line::Free,
            "e" => Line::End,
            _ => {
                let window = window(head, word)?;
                trees.push(Tree::Window(window.order));
                windows.push(window);
                continue;
            }
        };
        let (first, second) = (trees.pop()?, trees.pop()?);
        trees.push(Tree::Split(Box::new(Split {
            first,
            line,
            second,
        })));
    }
    let tree = trees.pop().filter(|_| trees.is_empty())?;
    windows.sort_by_key(|w| std::cmp::Reverse(w.order));
    let last = windows.len() - 1;
    let mut points = present.points.clone();
    let mut order = Vec::new();
    for Read {
        above,
        below,
        deepest,
        ..
    } in &windows
    {
        let mut way = chain(deepest);
        for to in way.iter().skip(1) {
            let old = points.iter().find(|p| p.to == *to).map(|p| p.last);
            let open = way.len() - way.iter().position(|p| p == to)? <= *below;
            if open {
                points.put(Pointer {
                    to: to.clone(),
                    last: old.unwrap_or(Last::InList),
                });
            }
        }
        way.truncate(way.len().checked_sub(*below)?);
        order.push(Window {
            at: way.pop()?,
            above: *above,
        });
    }
    let here = order.remove(0);
    let mut desktop = Desktop {
        here,
        left: order,
        tree: tree.map(&|order| Rank::try_from(last.saturating_sub(order)).unwrap_or(Rank::MAX)),
        points,
        habits: present.habits.clone(),
    }
    .settled();
    desktop.check().ok()?;
    // Under the deepest page nothing is open, whatever its list pointed at.
    for (rank, read) in (0..).zip(&windows) {
        if desktop.pages(rank).last() != Some(&read.deepest) {
            desktop.points.keep(|p| p.to.home() != read.deepest);
        }
    }
    desktop.tree = lined(&desktop, present);
    Some(desktop)
}

fn window<P: Address>(head: &P, word: &str) -> Option<Read<P>> {
    let mut parts = word.splitn(4, '.');
    let order = parts.next()?.parse().ok()?;
    let above = parts.next()?.parse().ok()?;
    let below = parts.next()?.parse().ok()?;
    let deepest = match parts.next() {
        Some(page) => P::parse(&unescape(page)?)?,
        None => head.clone(),
    };
    Some(Read {
        order,
        above,
        below,
        deepest,
    })
}

/// The tree of `read`, with the places of the lines of `present`.
fn lined<P: Address>(read: &Desktop<P>, present: &Desktop<P>) -> Tree<Rank> {
    let begins = |desktop: &Desktop<P>, tree: &Tree<Rank>| -> Vec<P> {
        let ranks = tree.leaves().into_iter();
        ranks.map(|rank| desktop.pages(rank)[0].clone()).collect()
    };
    let (of_read, of_present) = (begins(read, &read.tree), begins(present, &present.tree));
    let both = |mut pages: Vec<P>| {
        pages.retain(|p| of_read.contains(p) && of_present.contains(p));
        pages
    };
    let same = |a: &Tree<Rank>, b: &Tree<Rank>| {
        let (a, b) = (both(begins(read, a)), both(begins(present, b)));
        !a.is_empty() && same_set(&a, &b)
    };
    let mut lines: Vec<Line> = present.tree.splits().iter().map(|s| s.line).collect();
    if form(&read.tree) != form(&present.tree) {
        let there = present.tree.splits();
        let each = read.tree.splits().into_iter().map(|own| {
            let mut there = there.iter();
            let old = there.find(|s| same(&own.first, &s.first) && same(&own.second, &s.second));
            old.map_or(Line::Free, |s| s.line)
        });
        lines = each.collect();
    }
    relined(&read.tree, &mut lines.into_iter())
}

/// How many windows are on each side of each split, which is the form of the tree.
fn form(tree: &Tree<Rank>) -> Vec<(usize, usize)> {
    let sizes = tree.splits().into_iter();
    sizes
        .map(|s| (s.first.leaves().len(), s.second.leaves().len()))
        .collect()
}

/// The tree with each line that is not at its end where the one of `lines`, in the order of `splits`,
/// was put.
fn relined(tree: &Tree<Rank>, lines: &mut impl Iterator<Item = Line>) -> Tree<Rank> {
    let split = match tree {
        Tree::Window(rank) => return Tree::Window(*rank),
        Tree::Split(split) => split,
    };
    let line = match (split.line, lines.next()) {
        (Line::Free | Line::Put(_), Some(Line::Put(place))) => Line::Put(place),
        (line, Some(Line::Free | Line::Put(_) | Line::End) | None) => line,
    };
    Tree::Split(Box::new(Split {
        first: relined(&split.first, lines),
        line,
        second: relined(&split.second, lines),
    }))
}

/// Every byte but a letter or a digit as `_` and two hex digits.
fn escape(page: &str) -> String {
    let each = page.bytes().map(|b| {
        if b.is_ascii_alphanumeric() {
            char::from(b).to_string()
        } else {
            format!("_{b:02X}")
        }
    });
    each.collect()
}

/// `None` for a `_` without two hex digits after it, or bytes that are not UTF-8.
fn unescape(s: &str) -> Option<String> {
    let mut bytes = Vec::with_capacity(s.len());
    let mut rest = s.bytes();
    while let Some(b) = rest.next() {
        if b == b'_' {
            let hi = char::from(rest.next()?).to_digit(16)?;
            let lo = char::from(rest.next()?).to_digit(16)?;
            bytes.push(u8::try_from(hi * 16 + lo).ok()?);
        } else {
            bytes.push(b);
        }
    }
    String::from_utf8(bytes).ok()
}
