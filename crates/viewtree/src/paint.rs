//! The keyed diff: the tree last painted, a new view, and the patches between them.
//! Keyed rows already in relative order (a longest increasing subsequence) stay put; a lazy part
//! whose hash is the one drawn at its place last time is neither drawn nor compared.

use std::collections::{BTreeMap, BTreeSet};
use std::hash::Hash;

use crate::finger::{Finger, Phase};
use crate::node::{Attr, Element, Keying, Kids, Lazy, Listener, Never, Node, On, Run};
use crate::patch::{Patch, ROOT};
use crate::still::{Path, Place, Turn, Window};

type Painted<M> = Node<M, u32, Never>;

/// The mark on a control whose press waits, which is the painter's alone. [`Attr::Unfinished`] has the same name in the
/// page and is never set on a control, so no view sets or takes off the mark.
const BUSY: &str = "aria-busy";

/// Also the hash of each lazy part, by the id of the node it drew.
#[derive(Debug)]
pub struct Painter<M> {
    next: u32,
    painted: Painted<M>,
    handlers: BTreeMap<u32, Vec<Listener<M>>>,
    /// The handler of each finger that has landed and not ended, by the finger's id: it is the one that stood where the
    /// finger landed, whatever is drawn there by now.
    fingers: BTreeMap<u32, Listener<M>>,
    lazies: BTreeMap<u32, u64>,
    /// The elements drawn busy: a press waits for its answer. The mark is outside the view, so a
    /// repaint neither draws nor removes it.
    busy: BTreeSet<u32>,
}

impl<M: Clone> Painter<M> {
    #[must_use]
    pub fn start(view: Node<M>) -> (Self, Vec<Patch>) {
        let mut out = Vec::new();
        let mut painter = Self {
            next: ROOT + 1,
            painted: Node::Text(ROOT, String::new()),
            handlers: BTreeMap::new(),
            fingers: BTreeMap::new(),
            lazies: BTreeMap::new(),
            busy: BTreeSet::new(),
        };
        painter.painted = painter.create(view, ROOT, None, &mut out);
        (painter, out)
    }

    /// The patches that turn what was painted into `view`.
    pub fn paint(&mut self, view: Node<M>) -> Vec<Patch> {
        let mut out = Vec::new();
        // The empty text stands in only while the old tree is patched into the new one.
        let old = std::mem::replace(&mut self.painted, Node::Text(ROOT, String::new()));
        self.painted = self.patch(old, view, ROOT, &mut out);
        out
    }

    /// `None` when the element is gone, does not listen for `on`, or its handler answers none.
    #[must_use]
    pub fn message(&self, id: u32, on: On, words: String) -> Option<M> {
        self.handlers
            .get(&id)?
            .iter()
            .find(|l| l.on() == on)?
            .answer(words)
    }

    /// The message of an event as it happens. A finger is heard by the handler it landed on, from its landing to its
    /// end; anything else of it is not heard.
    pub fn hear(&mut self, id: u32, on: On, words: String) -> Option<M> {
        if on != On::Fingers {
            return self.message(id, on, words);
        }
        let Finger {
            id: finger, phase, ..
        } = Finger::read(&words)?;
        let listener = match phase {
            Phase::Landed if self.fingers.contains_key(&finger) => return None,
            Phase::Landed => {
                let listener = self.handlers.get(&id)?.iter().find(|l| l.on() == on)?;
                self.fingers
                    .entry(finger)
                    .or_insert(listener.clone())
                    .clone()
            }
            Phase::Moved => self.fingers.get(&finger)?.clone(),
            Phase::Lifted | Phase::Lost => self.fingers.remove(&finger)?,
        };
        listener.answer(words)
    }

    /// The rows among the elements `ids` name, as the browser reports what is in view, in document order. `anchor` is
    /// the element that the browser keeps in its place, the first in view; a page that stands at its start has none.
    #[must_use]
    pub fn window(&self, anchor: Option<u32>, ids: &[u32]) -> Window {
        let seen = self.rows().into_iter().filter(|(id, _)| ids.contains(id));
        Window {
            from: anchor
                .and_then(|id| place(&self.painted, id))
                .unwrap_or_default(),
            rows: seen.map(|(_, path)| path).collect(),
        }
    }

    /// Every row that is in no other row, by the id of its element, in document order.
    pub(crate) fn rows(&self) -> Vec<(u32, Path)> {
        let mut out = Vec::new();
        named(&self.painted, &mut Vec::new(), &mut out);
        out
    }

    #[must_use]
    pub fn is_busy(&self, id: u32) -> bool {
        self.busy.contains(&id)
    }

    /// Draws the element `id` busy, if it is still painted.
    pub fn mark_busy(&mut self, id: u32) -> Option<Patch> {
        (is_element(&self.painted, id) && self.busy.insert(id)).then(|| Patch::Set {
            id,
            name: BUSY.to_owned(),
            value: "true".to_owned(),
        })
    }

    /// Takes the mark off the element `id`, if it was busy and is still painted.
    pub fn clear_busy(&mut self, id: u32) -> Option<Patch> {
        self.busy.remove(&id).then(|| Patch::Unset {
            id,
            name: BUSY.to_owned(),
        })
    }

    fn id(&mut self) -> u32 {
        let id = self.next;
        self.next += 1;
        id
    }

    fn create(
        &mut self,
        view: Node<M>,
        parent: u32,
        before: Option<u32>,
        out: &mut Vec<Patch>,
    ) -> Painted<M> {
        match view {
            Node::Lazy(l) => {
                let node = self.create(l.draw(), parent, before, out);
                self.lazies.insert(id_of(&node), l.hash);
                node
            }
            Node::Text((), text) => {
                let id = self.id();
                out.push(Patch::Text {
                    id,
                    parent,
                    before,
                    text: text.clone(),
                });
                Node::Text(id, text)
            }
            Node::Foreign((), f) => {
                let id = self.id();
                out.push(Patch::Foreign {
                    id,
                    parent,
                    before,
                    kind: f.kind.to_owned(),
                    key: f.key.clone(),
                    props: f.props.clone(),
                });
                Node::Foreign(id, f)
            }
            Node::Block((), b) => {
                let id = self.id();
                out.push(Patch::Block {
                    id,
                    parent,
                    before,
                    key: b.key.clone(),
                    fallback: b.fallback.clone(),
                });
                Node::Block(id, b)
            }
            Node::Element(e) => {
                let Element {
                    tag,
                    attrs,
                    on,
                    kids,
                    ..
                } = *e;
                let id = self.id();
                out.push(Patch::Element {
                    id,
                    parent,
                    before,
                    tag,
                });
                for (a, v) in &attrs {
                    out.push(Patch::Set {
                        id,
                        name: a.name(),
                        value: v.clone(),
                    });
                }
                for l in &on {
                    out.push(Patch::Listen { id, on: l.on() });
                }
                if !on.is_empty() {
                    self.handlers.insert(id, on.clone());
                }
                let kids = kids.map(|x| self.create(x, id, None, out));
                Node::Element(Box::new(Element {
                    id,
                    tag,
                    attrs,
                    on,
                    kids,
                }))
            }
        }
    }

    fn remove(&mut self, old: &Painted<M>, out: &mut Vec<Patch>) {
        out.push(Patch::Remove { id: id_of(old) });
        self.forget(old);
    }

    fn forget(&mut self, old: &Painted<M>) {
        self.lazies.remove(&id_of(old));
        if let Node::Element(e) = old {
            self.handlers.remove(&e.id);
            self.busy.remove(&e.id);
            e.kids.nodes().for_each(|x| self.forget(x));
        }
    }

    fn patch(
        &mut self,
        old: Painted<M>,
        view: Node<M>,
        parent: u32,
        out: &mut Vec<Patch>,
    ) -> Painted<M> {
        let view = match view {
            Node::Lazy(l) => return self.lazy(old, &l, parent, out),
            Node::Text(..) | Node::Element(_) | Node::Foreign(..) | Node::Block(..) => view,
        };
        // What stands here now is drawn by no lazy part, whatever drew it before.
        self.lazies.remove(&id_of(&old));
        match (old, view) {
            (Node::Text(id, was), Node::Text((), text)) => {
                if was != text {
                    out.push(Patch::Retext {
                        id,
                        text: text.clone(),
                    });
                }
                Node::Text(id, text)
            }
            (Node::Foreign(id, was), Node::Foreign((), f))
                if was.kind == f.kind && was.key == f.key =>
            {
                if was.props != f.props {
                    out.push(Patch::Reprop {
                        id,
                        props: f.props.clone(),
                    });
                }
                Node::Foreign(id, f)
            }
            (Node::Block(id, was), Node::Block((), b)) => {
                if was != b {
                    out.push(Patch::Rekey {
                        id,
                        key: b.key.clone(),
                        fallback: b.fallback.clone(),
                    });
                }
                Node::Block(id, b)
            }
            (Node::Element(was), Node::Element(e)) if was.tag == e.tag => {
                self.element(*was, *e, out)
            }
            (old, view) => {
                let made = self.create(view, parent, Some(id_of(&old)), out);
                self.remove(&old, out);
                made
            }
        }
    }

    fn lazy(
        &mut self,
        old: Painted<M>,
        l: &Lazy<M>,
        parent: u32,
        out: &mut Vec<Patch>,
    ) -> Painted<M> {
        if self.lazies.get(&id_of(&old)) == Some(&l.hash) {
            return old;
        }
        let node = self.patch(old, l.draw(), parent, out);
        self.lazies.insert(id_of(&node), l.hash);
        node
    }

    fn element(
        &mut self,
        was: Element<M, u32, Never>,
        e: Element<M>,
        out: &mut Vec<Patch>,
    ) -> Painted<M> {
        let id = was.id;
        for a in unset(&was.attrs, &e.attrs) {
            out.push(Patch::Unset { id, name: a.name() });
        }
        for (a, v) in changed(&was.attrs, &e.attrs) {
            out.push(Patch::Set {
                id,
                name: a.name(),
                value: v.clone(),
            });
        }
        let (had, has) = (heard(&was.on), heard(&e.on));
        out.extend(had.difference(&has).map(|&on| Patch::Unlisten { id, on }));
        out.extend(has.difference(&had).map(|&on| Patch::Listen { id, on }));
        if e.on.is_empty() {
            self.handlers.remove(&id);
        } else {
            self.handlers.insert(id, e.on.clone());
        }
        let kids = match (was.kids, e.kids) {
            (Kids::Plain(olds), Kids::Plain(news)) => Kids::Plain(self.plain(olds, news, id, out)),
            (Kids::Keyed(_, olds), Kids::Keyed(keying, news)) => {
                Kids::Keyed(keying, Run(self.keyed(olds.0, news.0, id, out)))
            }
            (olds, news) => {
                olds.nodes().for_each(|x| self.remove(x, out));
                news.map(|x| self.create(x, id, None, out))
            }
        };
        Node::Element(Box::new(Element {
            id,
            tag: e.tag,
            attrs: e.attrs,
            on: e.on,
            kids,
        }))
    }

    fn plain(
        &mut self,
        olds: Vec<Painted<M>>,
        news: Vec<Node<M>>,
        parent: u32,
        out: &mut Vec<Patch>,
    ) -> Vec<Painted<M>> {
        let mut olds = olds.into_iter();
        let mut made = Vec::with_capacity(news.len());
        for view in news {
            made.push(match olds.next() {
                Some(old) => self.patch(old, view, parent, out),
                None => self.create(view, parent, None, out),
            });
        }
        for old in olds {
            self.remove(&old, out);
        }
        made
    }

    fn keyed(
        &mut self,
        olds: Vec<(String, Painted<M>)>,
        news: Vec<(String, Node<M>)>,
        parent: u32,
        out: &mut Vec<Patch>,
    ) -> Vec<(String, Painted<M>)> {
        let wanted: BTreeSet<&str> = news.iter().map(|(k, _)| k.as_str()).collect();
        let mut kept: BTreeMap<String, (usize, Painted<M>)> = BTreeMap::new();
        for (at, (k, old)) in olds.into_iter().enumerate() {
            if wanted.contains(k.as_str()) {
                kept.insert(k, (at, old));
            } else {
                self.remove(&old, out);
            }
        }
        // Each new row, patched where it was kept, with its old place; a new key is made below.
        let rows: Vec<(String, Matched<M>)> = news
            .into_iter()
            .map(|(k, view)| match kept.remove(&k) {
                Some((at, old)) => {
                    let node = self.patch(old, view, parent, out);
                    (k, Matched::Kept { at, node })
                }
                None => (k, Matched::New(view)),
            })
            .collect();
        let places: Vec<usize> = rows
            .iter()
            .filter_map(|(_, m)| match m {
                Matched::Kept { at, .. } => Some(*at),
                Matched::New(_) => None,
            })
            .collect();
        let stays: BTreeSet<usize> = increasing(&places).into_iter().map(|i| places[i]).collect();
        // From the end backwards, so `before` is always a node already in its place.
        let mut before: Option<u32> = None;
        let mut made = Vec::with_capacity(rows.len());
        for (k, row) in rows.into_iter().rev() {
            let node = match row {
                Matched::Kept { at, node } => {
                    if !stays.contains(&at) {
                        out.push(Patch::Move {
                            id: id_of(&node),
                            parent,
                            before,
                        });
                    }
                    node
                }
                Matched::New(view) => self.create(view, parent, before, out),
            };
            before = Some(id_of(&node));
            made.push((k, node));
        }
        made.reverse();
        made
    }
}

/// The attributes `now` no longer sets.
fn unset<'a>(
    was: &'a [(Attr, String)],
    now: &'a [(Attr, String)],
) -> impl Iterator<Item = Attr> + 'a {
    let gone = was.iter().filter(|(a, _)| !now.iter().any(|(b, _)| b == a));
    gone.map(|(a, _)| *a)
}

/// The attributes `now` sets that `was` did not set so.
fn changed<'a>(
    was: &'a [(Attr, String)],
    now: &'a [(Attr, String)],
) -> impl Iterator<Item = &'a (Attr, String)> {
    now.iter().filter(|set| !was.contains(set))
}

/// The events an element listens for.
fn heard<M>(on: &[Listener<M>]) -> BTreeSet<On> {
    on.iter().map(Listener::on).collect()
}

/// Whether painting `now` over `was` patches nothing, read from the two views without painting either. It stops at
/// the first difference, and a lazy part that kept its hash is not drawn.
pub(crate) fn alike<M>(was: &Node<M>, now: &Node<M>) -> bool {
    match (was, now) {
        (Node::Lazy(a), Node::Lazy(b)) => a.hash == b.hash || alike(a.drawn(), b.drawn()),
        (Node::Lazy(a), b) => alike(a.drawn(), b),
        (a, Node::Lazy(b)) => alike(a, b.drawn()),
        (Node::Text((), a), Node::Text((), b)) => a == b,
        (Node::Foreign((), a), Node::Foreign((), b)) => a == b,
        (Node::Block((), a), Node::Block((), b)) => a == b,
        (Node::Element(a), Node::Element(b)) => {
            a.tag == b.tag
                && unset(&a.attrs, &b.attrs).next().is_none()
                && changed(&a.attrs, &b.attrs).next().is_none()
                && heard(&a.on) == heard(&b.on)
                && match (&a.kids, &b.kids) {
                    (Kids::Plain(xs), Kids::Plain(ys)) => {
                        xs.len() == ys.len() && xs.iter().zip(ys).all(|(x, y)| alike(x, y))
                    }
                    (Kids::Keyed(_, xs), Kids::Keyed(_, ys)) => {
                        let mut rows = xs.0.iter().zip(&ys.0);
                        xs.0.len() == ys.0.len()
                            && rows.all(|((k, x), (l, y))| k == l && alike(x, y))
                    }
                    (xs, ys) => xs.nodes().chain(ys.nodes()).next().is_none(),
                }
        }
        (
            Node::Text(..) | Node::Foreign(..) | Node::Block(..) | Node::Element(_),
            Node::Text(..) | Node::Foreign(..) | Node::Block(..) | Node::Element(_),
        ) => false,
    }
}

enum Matched<M> {
    Kept { at: usize, node: Painted<M> },
    New(Node<M>),
}

fn is_element<M>(node: &Painted<M>, id: u32) -> bool {
    match node {
        Node::Element(e) => e.id == id || e.kids.nodes().any(|kid| is_element(kid, id)),
        Node::Text(..) | Node::Foreign(..) | Node::Block(..) | Node::Lazy(_) => false,
    }
}

fn named<M>(node: &Painted<M>, at: &mut Path, out: &mut Vec<(u32, Path)>) {
    let Node::Element(element) = node else {
        return;
    };
    match &element.kids {
        Kids::Plain(kids) => kids.iter().for_each(|kid| named(kid, at, out)),
        Kids::Keyed(keying, run) => {
            for (key, kid) in &run.0 {
                at.push(key.clone());
                match keying {
                    Keying::Rows => out.push((id_of(kid), at.clone())),
                    Keying::Named => named(kid, at, out),
                }
                at.pop();
            }
        }
    }
}

/// The way from `node` down to what is painted as `id`.
fn place<M>(node: &Painted<M>, id: u32) -> Option<Place> {
    if id_of(node) == id {
        return Some(Place::new());
    }
    let Node::Element(element) = node else {
        return None;
    };
    let (turn, mut rest) = match &element.kids {
        Kids::Plain(kids) => kids
            .iter()
            .enumerate()
            .find_map(|(nth, kid)| Some((Turn::Nth(nth), place(kid, id)?)))?,
        Kids::Keyed(_, run) => run
            .0
            .iter()
            .find_map(|(key, kid)| Some((Turn::Key(key.clone()), place(kid, id)?)))?,
    };
    rest.insert(0, turn);
    Some(rest)
}

fn id_of<M>(n: &Painted<M>) -> u32 {
    match n {
        Node::Text(id, _) | Node::Foreign(id, _) | Node::Block(id, _) => *id,
        Node::Element(e) => e.id,
        Node::Lazy(never) => match *never {},
    }
}

/// The places in `new` of the keys that stay where they are when `old` becomes `new`: of the keys
/// in both, a longest run already in the same relative order. The painter's own rule for keyed
/// rows, for a host that places keyed nodes itself; every other kept key moves.
#[must_use]
pub fn stays<K: Eq + Hash>(old: &[K], new: &[K]) -> Vec<usize> {
    let at: std::collections::HashMap<&K, usize> =
        old.iter().enumerate().map(|(i, k)| (k, i)).collect();
    let kept: Vec<(usize, usize)> = new
        .iter()
        .enumerate()
        .filter_map(|(n, k)| at.get(k).map(|&o| (n, o)))
        .collect();
    let places: Vec<usize> = kept.iter().map(|&(_, o)| o).collect();
    increasing(&places).into_iter().map(|i| kept[i].0).collect()
}

/// The indices of a longest strictly increasing subsequence of `xs` (patience sorting).
fn increasing(xs: &[usize]) -> Vec<usize> {
    let mut from: Vec<Option<usize>> = vec![None; xs.len()];
    let mut tails: Vec<usize> = Vec::new();
    for (i, &x) in xs.iter().enumerate() {
        let at = tails.partition_point(|&t| xs[t] < x);
        from[i] = at.checked_sub(1).map(|p| tails[p]);
        if at == tails.len() {
            tails.push(i);
        } else {
            tails[at] = i;
        }
    }
    let mut out = Vec::with_capacity(tails.len());
    let mut at = tails.last().copied();
    while let Some(i) = at {
        out.push(i);
        at = from[i];
    }
    out.reverse();
    out
}
