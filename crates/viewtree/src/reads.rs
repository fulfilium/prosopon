//! Pages that only read: a page of what the server answers, with no write and so no store, replica or clock.
//!
//! A [`Read<T>`] is a question, or two joined, and how to stand its answers as a `T`. It is the
//! [`Reading`] of `kit` made from the newest answer to each question, so it adds no second reading type: `map`
//! is [`Reading::map`] and `zip` is [`Reading::both`], where an error beats loading and the first error wins.
//! The questions a read asks are a set of paths: [`Read::questions`] of `read(q)` is `{path of q}`, of `map` the
//! same set, and of `zip` the union. A question carries its place, so the host serves each one as a GET of its path.
//! The set follows from the expression, with one named exception: [`read_after`] asks a question that depends on an
//! answer, so its set holds the dependent path only once the first answer has come, and the page waits twice.
//!
//! [`page`] pairs a [`Head`], a read, and a view of the answer, `fn(&T) -> Node`. The head is what the page says
//! whatever the answers. The view is given the answer and never a standing, so a page cannot forget the loading or
//! the refused case. The application gives one [`Frame`] to the runtime, once: it draws the head, in every standing,
//! and the page's [`Standing`], the page's own view inside it when there is an answer, in the application's chrome.
//! What the chrome needs to know of the person, such as their time zone, is the frame's [`Frame::Data`]: the host
//! gives it once, as the runtime's flags. A page has none.
//! [`Plain`] is the frame the library draws when none is given: "Loading…" until every answer has come and, when the
//! server was not reached and an answer is still missing, the words and a "Try again" press. An answer already held
//! stays shown through a lost connection, as [`Standing::Behind`], which says since when: the instant the source
//! stamped on the newest answer held. A server that refuses a question is a [`Standing::Refused`] in its own words,
//! as is a body that does not decode, in the decoder's. A page that wants the standing in its own view reads it with
//! [`Read::reading`].
//!
//! The runtime holds what the server last said to each path, a body or a refusal, and whether it was reached at the last
//! try: an answer and a refusal both reach it, and only a failed try does not. Online, it listens to each question that
//! is not refused as a [`Fetching::Get`], so a refused question leaves the page's other questions asked and shown. No
//! timer asks a refused question again: "Try again", and the network's return after a loss, forget the refusals, and a
//! reload starts with none. Offline, the runtime waits for the network. [`Reads`] is that runtime, a [`Program`] and a
//! [`Hosted`] one, for an app to export.

use std::collections::{BTreeMap, BTreeSet};
use std::marker::PhantomData;
use std::rc::Rc;

use prodrome_json::FromJson;

use crate::Attr;
use crate::answer::NO_ANSWER;
use crate::gap::TRY_AGAIN;
use crate::host::Hosted;
use crate::kinded;
use crate::kit::Reading;
use crate::live::{Heard, Refusal};
use crate::node::{Never, Node};
use crate::page::{Input, Reply};
use crate::part_view as view;
use crate::program::Program;
use crate::replica::Network;
use crate::subs::Subs;

/// A question the server answers: the path the host fetches, and the type of the answer.
#[diagnostic::on_unimplemented(
    message = "`{Self}` is not a `Question`",
    label = "`read` and `read_after` ask a question, so the page's questions show in its expression",
    note = "declare one with `question!(Name, \"/path\", Answer)`, or implement `Question` with its `Answer` and `path`"
)]
pub trait Question {
    type Answer: FromJson + Clone + 'static;
    /// The path the host fetches for the answer.
    fn path(&self) -> String;
}

/// A question as a type: `question!(Added, "/added", u64)`.
#[macro_export]
macro_rules! question {
    ($name:ident, $path:expr, $answer:ty) => {
        struct $name;
        impl $crate::reads::Question for $name {
            type Answer = $answer;
            fn path(&self) -> String {
                $path.to_owned()
            }
        }
    };
}

/// An answer to a path: its body, and the instant the source heard it, in milliseconds since the epoch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Body {
    pub path: String,
    pub body: Vec<u8>,
    pub at: i64,
}

/// What the server last said to a path: a body, and when it was heard, or that it will not answer, in its words.
#[derive(Debug, Clone, PartialEq)]
enum Held {
    Body { body: Vec<u8>, at: i64 },
    Refused { words: String },
}

/// The newest answer to each path, as the server last said it, and whether it was reached.
#[derive(Debug, Clone, PartialEq)]
pub struct Newest {
    held: BTreeMap<String, Held>,
    network: Network,
}

impl Default for Newest {
    fn default() -> Self {
        Self {
            held: BTreeMap::new(),
            network: Network::Online,
        }
    }
}

impl Newest {
    /// The server answered `path`: the body replaces the one before it, and the server is reached.
    pub fn hear(&mut self, Body { path, body, at }: Body) {
        self.held.insert(path, Held::Body { body, at });
        self.network = Network::Online;
    }

    /// The server answered `path` that it will not, in these words, so the server is reached. They stand in place of
    /// what it said before, and `path` is not asked again while they stand.
    pub fn refuse(&mut self, path: String, words: String) {
        self.held.insert(path, Held::Refused { words });
        self.network = Network::Online;
    }

    fn refused(&self, path: &str) -> bool {
        match self.held.get(path) {
            Some(Held::Refused { .. }) => true,
            Some(Held::Body { .. }) | None => false,
        }
    }

    /// When the newest of the answers held to `paths` was heard; none while none of them has come.
    fn latest(&self, paths: &BTreeSet<String>) -> Option<i64> {
        paths
            .iter()
            .filter_map(|path| match self.held.get(path) {
                Some(Held::Body { at, .. }) => Some(*at),
                Some(Held::Refused { .. }) | None => None,
            })
            .max()
    }

    /// The server was not reached. The answers held are kept.
    pub fn lose(&mut self) {
        self.network = Network::Offline;
    }

    const fn network(&self) -> Network {
        self.network
    }

    /// The network is back after a loss, or the person asked again: the refusals are forgotten, so their questions are
    /// loading and asked, and the answers held are kept.
    pub fn retry(&mut self) {
        self.held.retain(|_, held| match held {
            Held::Body { .. } => true,
            Held::Refused { .. } => false,
        });
        self.network = Network::Online;
    }

    fn standing<A: FromJson>(&self, path: &str) -> Reading<A> {
        match (self.held.get(path), self.network) {
            (Some(Held::Body { body, .. }), _) => prodrome_json::from_slice(body).map_or_else(
                |refused| Reading::Error {
                    e: refused.to_string(),
                },
                |v| Reading::Val { v },
            ),
            (Some(Held::Refused { words }), _) => Reading::Error { e: words.clone() },
            (None, Network::Online) => Reading::Loading,
            (None, Network::Offline) => Reading::Error {
                e: NO_ANSWER.to_owned(),
            },
        }
    }
}

/// How the newest answers stand as a `T`.
type Stand<T> = Rc<dyn Fn(&Newest) -> Reading<T>>;

/// The paths to ask, given the newest answers.
type Asks = Rc<dyn Fn(&Newest) -> BTreeSet<String>>;

/// What to ask and how to stand its answers as a `T`.
pub struct Read<T> {
    asks: Asks,
    stand: Stand<T>,
}

// By hand: a derive would ask `T` to be `Clone`.
impl<T> Clone for Read<T> {
    fn clone(&self) -> Self {
        Self {
            asks: Rc::clone(&self.asks),
            stand: Rc::clone(&self.stand),
        }
    }
}

/// The read of one question.
#[must_use]
pub fn read<Q: Question>(question: &Q) -> Read<Q::Answer> {
    let path = question.path();
    Read {
        asks: Rc::new({
            let path = path.clone();
            move |_| BTreeSet::from([path.clone()])
        }),
        stand: Rc::new(move |newest| newest.standing(&path)),
    }
}

/// The read of a question that depends on an answer: `first` is asked, and once it has a value `a`, so is `ask(&a)`.
/// The answer is the dependent one; `zip` a clone of `first` to keep both. While `first` is loading or refused the
/// dependent question is not asked and the read stands as `first` does.
#[must_use]
pub fn read_after<T: 'static, Q: Question + 'static>(
    first: Read<T>,
    ask: fn(&T) -> Q,
) -> Read<Q::Answer> {
    let (asks, stand) = (first.asks, first.stand);
    Read {
        asks: Rc::new({
            let stand = Rc::clone(&stand);
            move |newest| {
                let mut paths = asks(newest);
                if let Reading::Val { v } = stand(newest) {
                    paths.insert(ask(&v).path());
                }
                paths
            }
        }),
        stand: Rc::new(move |newest| match stand(newest) {
            Reading::Val { v } => newest.standing(&ask(&v).path()),
            Reading::Loading => Reading::Loading,
            Reading::Error { e } => Reading::Error { e },
        }),
    }
}

impl<T: 'static> Read<T> {
    /// The questions the read asks, given the newest answers.
    #[must_use]
    pub fn questions(&self, newest: &Newest) -> BTreeSet<String> {
        (self.asks)(newest)
    }

    /// How the newest answers stand as a `T`.
    #[must_use]
    pub fn stand(&self, newest: &Newest) -> Reading<T> {
        (self.stand)(newest)
    }

    /// The same questions, the answer changed.
    #[must_use]
    pub fn map<U: 'static>(self, f: fn(T) -> U) -> Read<U> {
        let stand = self.stand;
        Read {
            asks: self.asks,
            stand: Rc::new(move |newest| stand(newest).map(f)),
        }
    }

    /// The same questions, answered at once: the view is handed the standing of the answer, loading and refused included.
    /// It waits for nothing, so a page that wants to draw its own loading asks with this, and `zip` stays strict.
    #[must_use]
    pub fn reading(self) -> Read<Reading<T>> {
        let stand = self.stand;
        Read {
            asks: self.asks,
            stand: Rc::new(move |newest| Reading::Val { v: stand(newest) }),
        }
    }

    /// Both reads' questions; the answer is both answers once both have come.
    #[must_use]
    pub fn zip<U: Clone + 'static>(self, other: Read<U>) -> Read<(T, U)>
    where
        T: Clone,
    {
        let (a, b) = (self.stand, other.stand);
        Read {
            asks: {
                let (a, b) = (self.asks, other.asks);
                Rc::new(move |newest| a(newest).union(&b(newest)).cloned().collect())
            },
            stand: Rc::new(move |newest| {
                a(newest)
                    .both(&b(newest))
                    .map(|(a, b)| (a.clone(), b.clone()))
            }),
        }
    }
}

/// The part of a page that reads no answer: its title and the text that is fixed. It is given once, next to the reads,
/// and the frame draws it in every standing, so a page that is loading or refused still says which page it is.
pub struct Head<M> {
    pub title: String,
    pub text: Vec<Node<M>>,
}

/// A head of a title alone.
#[must_use]
pub fn head(title: impl Into<String>) -> Head<Never> {
    Head {
        title: title.into(),
        text: Vec::new(),
    }
}

impl<M> Head<M> {
    /// The same head, with `text` after what it held.
    #[must_use]
    pub fn text(mut self, text: Node<M>) -> Self {
        self.text.push(text);
        self
    }
}

/// A page that reads: what it says whatever the answers, the answers, and how they are drawn.
pub struct Page<T> {
    pub head: Head<Never>,
    pub reads: Read<T>,
    pub view: fn(&T) -> Node<Never>,
}

/// A page of what the server answers.
#[must_use]
pub const fn page<T>(head: Head<Never>, reads: Read<T>, view: fn(&T) -> Node<Never>) -> Page<T> {
    Page { head, reads, view }
}

/// An app's page of reads, as a type the runtime can name.
pub trait Defines: 'static {
    type T: Clone + 'static;
    fn page() -> Page<Self::T>;
}

/// How a page stands, with `B` what it shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Standing<B> {
    /// Every answer is held and the server was reached at the last one.
    Shown(B),
    /// Every answer is held, and the server was not reached since `since`, when the newest of them was heard.
    Behind { body: B, since: i64 },
    /// An answer has not come.
    Loading,
    /// An answer will not come, or does not read, in these words.
    Refused { words: String },
}

impl<B> Standing<B> {
    /// The same standing, `f` applied to what is shown.
    pub fn map<C>(self, f: impl FnOnce(B) -> C) -> Standing<C> {
        match self {
            Self::Shown(b) => Standing::Shown(f(b)),
            Self::Behind { body, since } => Standing::Behind {
                body: f(body),
                since,
            },
            Self::Loading => Standing::Loading,
            Self::Refused { words } => Standing::Refused { words },
        }
    }
}

/// The press that asks again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Again;

/// How an application draws any page's standing in its chrome. Given to [`Reads`] once.
pub trait Frame: 'static {
    /// What the chrome reads besides the page, decoded from the flags the host opens the runtime with.
    type Data: FromJson + Clone + 'static;
    /// The head is the page's own and is drawn in every standing; the standing holds the page's view or its words.
    fn draw(data: &Self::Data, head: Head<Again>, standing: Standing<Node<Again>>) -> Node<Again>;
}

/// The library's frame. It reads nothing, so a host opens it with `null`.
pub struct Plain;

impl Frame for Plain {
    type Data = ();
    fn draw((): &(), head: Head<Again>, standing: Standing<Node<Again>>) -> Node<Again> {
        let under = match standing {
            Standing::Shown(body) | Standing::Behind { body, .. } => body,
            Standing::Loading => view! { P "loading" ["Loading…"] },
            Standing::Refused { words } => view! { Div [
                view! { P "refused" [words] },
                view! { Button "again" {Attr::Type => "button"} @click(Again) [TRY_AGAIN] },
            ] },
        };
        view! { Div [view! { P "title" [head.title] }, head.text, under] }
    }
}

/// A node that sends nothing, as one that can send the press.
fn quiet(node: Node<Never>) -> Node<Again> {
    node.map(|never| match never {})
}

/// The runtime of a page of reads.
pub struct Reads<D, F = Plain>(PhantomData<(D, F)>);

/// The source of a page of reads: a GET of one path, or a wait for the network.
#[derive(Debug, Clone, PartialEq, serde::Serialize, ts_rs::TS)]
#[serde(tag = "type")]
pub enum Fetching {
    Get { path: String },
    Wait,
}

/// The name of a source: one for each path asked, and one for the wait.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Slot {
    Path(String),
    Network,
}

kinded!(Slot: Path, Network);

#[derive(Debug, Clone)]
pub enum Msg {
    /// A path was answered with a body.
    Took(Body),
    /// A path was answered that the server will not, in these words.
    Refused { path: String, words: String },
    /// The server was not reached.
    Unreached,
    /// The network is back.
    Online,
    /// The person asked again.
    Again,
}

impl<D: Defines, F: Frame> Program for Reads<D, F> {
    type Model = (Newest, F::Data);
    type Msg = Msg;
    type Effect = Never;
    type Flags = F::Data;
    type Slot = Slot;
    type Sub = Fetching;

    fn init(data: F::Data) -> (Self::Model, Vec<Never>) {
        ((Newest::default(), data), Vec::new())
    }

    fn update((newest, _): &mut Self::Model, msg: Msg) -> Vec<Never> {
        match msg {
            Msg::Took(answer) => newest.hear(answer),
            Msg::Refused { path, words } => newest.refuse(path, words),
            Msg::Unreached => newest.lose(),
            // Each source may say the network is back; with no loss before it, there is nothing to take up again.
            Msg::Online => match newest.network {
                Network::Offline => newest.retry(),
                Network::Online => {}
            },
            Msg::Again => newest.retry(),
        }
        Vec::new()
    }

    fn view((newest, data): &Self::Model) -> Node<Msg> {
        let Page { head, reads, view } = D::page();
        let standing = match reads.stand(newest) {
            Reading::Loading => Standing::Loading,
            Reading::Error { e } => Standing::Refused { words: e },
            Reading::Val { v } => match newest.network() {
                Network::Online => Standing::Shown(view(&v)),
                // Behind is a page that was shown: with no answer ever heard there is nothing to be behind.
                Network::Offline => match newest.latest(&reads.questions(newest)) {
                    Some(since) => Standing::Behind {
                        body: view(&v),
                        since,
                    },
                    None => Standing::Refused {
                        words: NO_ANSWER.to_owned(),
                    },
                },
            },
        };
        let head = Head {
            title: head.title,
            text: head.text.into_iter().map(quiet).collect(),
        };
        F::draw(data, head, standing.map(quiet)).map(|Again| Msg::Again)
    }

    fn subscriptions((newest, _): &Self::Model) -> Subs<Slot, Fetching> {
        match newest.network {
            Network::Online => D::page()
                .reads
                .questions(newest)
                .iter()
                .filter(|path| !newest.refused(path))
                .map(|path| {
                    (
                        Slot::Path(path.clone()),
                        Fetching::Get { path: path.clone() },
                    )
                })
                .collect(),
            Network::Offline => Subs::new().with(Slot::Network, Fetching::Wait),
        }
    }
}

impl<D: Defines, F: Frame> Hosted for Reads<D, F> {
    type Told = Never;
    fn told(effect: Never, _: impl FnMut(Slot) -> crate::Handle) -> Never {
        effect
    }

    type Input = Input<Never>;
    fn input(input: Input<Never>, ask: impl FnOnce(crate::Handle) -> Option<Slot>) -> Option<Msg> {
        match input.heard::<Never>() {
            Ok((handle, heard)) => ask(handle).and_then(|slot| match (heard, slot) {
                (Heard::Refused(Refusal::Words(words)), Slot::Path(path)) => {
                    Some(Msg::Refused { path, words })
                }
                (Heard::Unreached | Heard::Garbled, _) => Some(Msg::Unreached),
                (Heard::Online, _) => Some(Msg::Online),
                (Heard::Refused(Refusal::Words(_)), Slot::Network)
                | (Heard::Refused(Refusal::Unkept(_)), _) => None,
                (Heard::Took(never), _) => match never {},
            }),
            Err(never) => match never {},
        }
    }

    type Reply = Reply<Never>;
    fn reply(
        reply: Reply<Never>,
        text: Vec<u8>,
        ask: impl FnOnce(crate::Handle) -> Option<Slot>,
    ) -> Option<Msg> {
        match reply.stored() {
            Ok((handle, at)) => ask(handle).and_then(|slot| match slot {
                Slot::Path(path) => Some(Msg::Took(Body {
                    path,
                    body: text,
                    at,
                })),
                Slot::Network => None,
            }),
            Err(never) => match never {},
        }
    }
}
