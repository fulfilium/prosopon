use crate::catalogue::Catalogued;
use partnames::Attr::{AriaDisabled, Data};
use partnames::node::{El, Never, text};
use partnames::part::el_for;
use partnames::{Node, Shortcut, Tag, view};

use crate::go::Go;
use crate::label::{Label, Shows};

/// What a press means. The look answers it: one act among others, or one that takes something away. The
/// main act is no tone: only a [`Body`](crate::Body) draws it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Quiet,
    Destructive,
}

impl Tone {
    /// The classes of a control `base` of this tone.
    pub(crate) fn class(self, base: &str) -> String {
        match self {
            Tone::Quiet => format!("tap {base}"),
            Tone::Destructive => format!("tap {base} destructive"),
        }
    }

    /// The `button` of this tone.
    ///
    /// ```
    /// use components::{Go, Tone};
    /// let leave = Tone::Destructive.button("Leave", Go::Act("leave"));
    /// ```
    #[must_use]
    pub fn button<A: Clone + 'static>(self, shows: impl Into<Shows>, go: Go<A>) -> Node<A> {
        self.tap(&shows.into(), go, |e| e)
    }

    /// A `button` that `keys` press too.
    ///
    /// ```
    /// use components::{Go, Tone};
    /// use viewtree::Shortcut::{Enter, Space};
    /// let play = Tone::Quiet.keyed(&[Space, Enter], "Play", Go::Act("play"));
    /// ```
    #[must_use]
    pub fn keyed<A: Clone + 'static>(
        self,
        keys: &[Shortcut],
        shows: impl Into<Shows>,
        go: Go<A>,
    ) -> Node<A> {
        self.tap(&shows.into(), go, |e| e.shortcuts(keys))
    }

    fn tap<A: Clone + 'static>(
        self,
        shows: &Shows,
        go: Go<A>,
        mark: impl FnOnce(El<A>) -> El<A>,
    ) -> Node<A> {
        let class = self.class(&shows.class("button"));
        Go::tap(Some(go), &class, shows.nodes(), |e, _| {
            mark(shows.named(e, None))
        })
    }
}

/// Do one thing: a press sends the act, or goes to the link. It shows words, or a drawing that is then the whole
/// button: it has no box of its own, and its target, its press and its ring are the drawing's, rounded by
/// `--r-control`. The one main act of a page or a sheet goes with its [`Body`](crate::Body).
///
/// ```
/// use components::{Go, button};
/// let later = button("Not now", Go::Act("later"));
/// let help = button("Help", Go::<&str>::Link("#/help".into()));
/// ```
///
/// A drawing as the whole button, named for a screen reader:
///
/// ```
/// use components::{Go, Shows, button, label};
/// let disc = button(Shows::drawn("Record", vec![label("a disc")]), Go::Act("record"));
/// ```
#[must_use]
pub fn button<A: Clone + 'static>(shows: impl Into<Shows>, go: Go<A>) -> Node<A> {
    Tone::Quiet.button(shows, go)
}

/// A button that cannot be pressed. It says why under what it shows and has no handler.
///
/// ```
/// use components::button_unavailable;
/// let send = button_unavailable::<&str>("Send", "Write a message first");
/// ```
#[must_use]
pub fn button_unavailable<A: Clone + 'static>(
    shows: impl Into<Shows>,
    why: impl Into<String>,
) -> Node<A> {
    let shows = shows.into();
    inert(
        &shows.class("tap button"),
        &shows,
        Inert::Refused(&why.into()),
    )
}

/// A button that the view says waits: the program cannot take its press yet. It has no handler, and what it shows is
/// all that says the wait, so show words or a drawing that do. Its words are ink, not the act colour; a drawing keeps
/// its colours. No wheel is drawn on it, also while the host's mark for an unanswered press is on it. [`button`] in
/// its place is the same element, which takes a press at once unless that mark is still on it; a button that goes to a
/// link is another element.
///
/// ```
/// use components::button_waiting;
/// let disc = button_waiting::<&str>("Waiting for the microphone");
/// ```
#[must_use]
pub fn button_waiting<A: Clone + 'static>(shows: impl Into<Shows>) -> Node<A> {
    let shows = shows.into();
    inert(&shows.class("tap button"), &shows, Inert::Waiting)
}

/// Why a button takes no press.
#[derive(Clone, Copy)]
enum Inert<'a> {
    Waiting,
    Refused(&'a str),
}

fn inert<A: Clone + 'static>(class: &str, shows: &Shows, inert: Inert) -> Node<A> {
    let mut kids = shows.nodes();
    match inert {
        Inert::Waiting => {}
        Inert::Refused(why) => kids.push(view! { Span "why" [why] }),
    }
    Go::tap(None, class, kids, |e, _| {
        let e = e.set(AriaDisabled, "true");
        match inert {
            Inert::Waiting => shows.named(e.set(Data("waiting"), "true"), None),
            Inert::Refused(why) => shows.named(e, Some(why)),
        }
    })
}

/// The main act of a page or a sheet: what a press does, or why it cannot be done yet.
pub(crate) fn main_act<A: Clone + 'static>(label: &Label, go: Result<Go<A>, String>) -> Node<A> {
    let class = "tap button main";
    match go {
        Ok(go) => Go::tap(Some(go), class, label.nodes(), |e, _| e),
        Err(why) => inert(class, &label.clone().into(), Inert::Refused(&why)),
    }
}

/// The way back from a page.
pub(crate) fn way_back<A: Clone + 'static>(label: &Label, go: Go<A>) -> Node<A> {
    Go::tap(Some(go), "tap button back", label.nodes(), |e, _| e)
}

/// An edged button, or one that is a drawing, in the states a finger, a key, an answer, a refusal and a wait of the
/// view's give it; `waits` is what it shows then. What holds a press, a ring or the host's mark is the browser, and the
/// gallery's scene makes it so.
fn held(piece: &'static str, shows: &Shows, why: &str, waits: &Shows) -> Vec<Catalogued> {
    let can = || button(shows.clone(), Go::Act(()));
    let own = || button_waiting(waits.clone());
    crate::catalogue::states(
        piece,
        [
            ("rest", can()),
            ("pressed", can()),
            ("keyboard ring", can()),
            ("waiting", can()),
            ("refused", button_unavailable(shows.clone(), why)),
            ("own wait", own()),
            ("own wait, pressed", own()),
            ("own wait, keyboard ring", own()),
            ("own wait, marked", own()),
        ],
    )
}

/// The button in each of its states.
#[must_use]
pub(crate) fn catalogue() -> Vec<Catalogued> {
    let dial = |words: &str| {
        el_for::<Never>(Tag::Span, "", "dial")
            .child(text(words))
            .node()
    };
    let mut all = crate::catalogue::states(
        "button",
        [
            ("available", button("Not now", Go::Act(()))),
            (
                "destructive",
                Tone::Destructive.button("Leave", Go::Act(())),
            ),
            ("link", button("Open the list", Go::Link("#/list".into()))),
            (
                "unavailable",
                button_unavailable("Send", "Write a message first"),
            ),
        ],
    );
    all.extend(held(
        "outlined_button",
        &"Stop".into(),
        "Nothing is playing",
        &"Waiting for Ada".into(),
    ));
    all.extend(held(
        "round_button",
        &Shows::drawn("Record", vec![dial("Record")]),
        "Allow the microphone first",
        &Shows::drawn("Waiting for the microphone", vec![dial("Waiting")]),
    ));
    all
}
