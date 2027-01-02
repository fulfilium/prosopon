//! The laws every part obeys, as checks a part's standing test runs over its own views.

use std::cell::Cell;
use std::collections::BTreeSet;
use std::fmt::Debug;
use std::hash::Hash;

use partnames::gap::{Mark, STILL_TRYING, TRY_AGAIN};
use partnames::node::{Element, Kids, On, Place};
use partnames::optic::{Draw, Optic, Prism, Put, Then, over};
use partnames::part::LIBRARY;
use partnames::{Attr, Moment, Node, Painter, Patch, Slid, view};

use crate::disclosure::Fold;
use crate::field::{AnyKind, Case, Keyed, Said};
use crate::home::{Application, Opened};
use crate::layout::{Layout, numbered, rows, section};
use crate::mention::Leads;

fn elements<M>(node: &Node<M>, into: &mut Vec<ElementInfo>) {
    node.elements(&mut |_, e| into.push(ElementInfo::of(e)));
}

/// Whether these classes hold the library's name for `word`.
fn has(class: &str, word: &str) -> bool {
    class.split_whitespace().any(|c| c == LIBRARY.of(word))
}

fn is<M>(e: &Element<M>, word: &str) -> bool {
    e.attrs
        .iter()
        .any(|(a, v)| *a == Attr::Class && has(v, word))
}

/// What takes a touch on a node: a handler of the view, or a link. A key is heard wherever it is pressed and is no touch.
#[derive(Debug, PartialEq)]
enum Touch {
    Handler,
    Link,
}

struct ElementInfo {
    tag: partnames::Tag,
    text: String,
    class: String,
    named_by: Option<String>,
    invalid: Option<String>,
    described_by: Option<String>,
    selected: Option<String>,
    expanded: Option<String>,
    controls: Option<String>,
    label: Option<String>,
    kind: Option<String>,
    placeholder: Option<String>,
    attrs: Vec<(Attr, String)>,
    id: Option<String>,
    touch: Option<Touch>,
}

impl ElementInfo {
    fn of<M>(e: &Element<M>) -> Self {
        let attr = |a: Attr| {
            e.attrs
                .iter()
                .find(|(b, _)| *b == a)
                .map(|(_, v)| v.clone())
        };
        let touch = if e.on.iter().any(|l| l.on() != On::Stroke) {
            Some(Touch::Handler)
        } else if e.tag == partnames::Tag::A && attr(Attr::Href).is_some() {
            Some(Touch::Link)
        } else {
            None
        };
        Self {
            tag: e.tag,
            text: e.kids.nodes().map(Node::words).collect(),
            class: attr(Attr::Class).unwrap_or_default(),
            named_by: attr(Attr::For),
            invalid: attr(Attr::AriaInvalid),
            described_by: attr(Attr::AriaDescribedby),
            selected: attr(Attr::AriaSelected),
            expanded: attr(Attr::AriaExpanded),
            controls: attr(Attr::AriaControls),
            label: attr(Attr::AriaLabel),
            kind: attr(Attr::Type),
            placeholder: attr(Attr::Placeholder),
            attrs: e.attrs.clone(),
            id: attr(Attr::Id),
            touch,
        }
    }
}

/// Law 1: a second view of the same data diffs to no patch.
#[doc(alias = "label")]
#[doc(alias = "page")]
pub fn draw_is_idempotent<M: Clone + 'static>(view: impl Fn() -> Node<M>) {
    let (mut painter, _) = Painter::start(view());
    let again = painter.paint(view());
    assert!(again.is_empty(), "a second view painted {again:?}");
}

/// A mention is one link; with nowhere to lead it takes no press.
#[doc(alias = "mention")]
pub fn mention_is_one_link<M>(node: &Node<M>, words: &str, behind: &str, leads: &Leads) {
    let mut all = Vec::new();
    elements(node, &mut all);
    let [link] = all
        .iter()
        .filter(|e| e.tag == partnames::Tag::A)
        .collect::<Vec<_>>()[..]
    else {
        panic!("a mention is one element that links");
    };
    assert!(
        link.text.contains(words) && link.text.contains(behind),
        "{}",
        link.text
    );
    let href = link.attrs.iter().find(|(a, _)| *a == Attr::Href);
    match leads {
        Leads::To(to) => assert_eq!(href.map(|(_, h)| h), Some(to)),
        Leads::Nowhere => assert_eq!((href, &link.touch), (None, &None)),
    }
}

/// What is open is marked, and heard so.
///
/// No other link is, and each open page of an application has a link.
#[doc(alias = "home")]
pub fn home_marks_what_is_open<M>(node: &Node<M>, applications: &[Application], opened: &[Opened]) {
    let mut all = Vec::new();
    elements(node, &mut all);
    let listed = |o: &&Opened| applications.iter().any(|a| a.href == o.under);
    let open: BTreeSet<&str> = opened
        .iter()
        .filter(listed)
        .flat_map(|o| [o.under.as_str(), o.page.href.as_str()])
        .collect();
    let mut seen = BTreeSet::new();
    for link in all.iter().filter(|e| e.touch == Some(Touch::Link)) {
        let href = link.attrs.iter().find(|(a, _)| *a == Attr::Href);
        let href = href.map_or("", |(_, v)| v.as_str());
        let marked = link.attrs.iter().any(|(a, _)| *a == Attr::Data("open"));
        assert_eq!(marked, open.contains(href), "{href}");
        assert_eq!(link.text.ends_with(", open"), marked, "{}", link.text);
        seen.insert(href.to_owned());
    }
    for page in open {
        assert!(seen.contains(page), "{page} is open and has no link");
    }
}

/// The line at the bottom has one button for each action it was given, and no other, so none is lost where the row is
/// short of room. One that cannot be done is said to be so, with why. `offered` is each action by the name a screen
/// reader says, with why not.
pub fn the_line_offers_what_the_page_does<M>(node: &Node<M>, offered: &[(String, Option<String>)]) {
    let mut all = Vec::new();
    elements(node, &mut all);
    let mut drawn: Vec<(String, bool)> = all
        .iter()
        .filter(|e| e.tag == partnames::Tag::Button)
        .map(|e| {
            let refused = e.attrs.iter().any(|(a, _)| *a == Attr::AriaDisabled);
            (e.label.clone().unwrap_or_default(), refused)
        })
        .collect();
    let mut wanted: Vec<(String, bool)> = offered
        .iter()
        .map(|(name, why)| match why {
            Some(why) => (format!("{name} {why}"), true),
            None => (name.clone(), false),
        })
        .collect();
    drawn.sort_unstable();
    wanted.sort_unstable();
    assert_eq!(drawn, wanted);
}

/// Law 3: every node that takes a tap, a handler or a link carries the `tap` class, which sets `min-height: var(--tap)`.
#[doc(alias = "button")]
#[doc(alias = "button_unavailable")]
#[doc(alias = "checkbox")]
#[doc(alias = "toggle")]
pub fn thumb_size<M>(node: &Node<M>) {
    let mut all = Vec::new();
    elements(node, &mut all);
    for (e, touch) in all.iter().filter_map(|e| Some((e, e.touch.as_ref()?))) {
        assert!(
            has(&e.class, "tap"),
            "a node taking a touch as {touch:?} has class {:?}, not `tap`",
            e.class
        );
    }
}

/// What waits and what it becomes are one element: the patches from one to the other make and remove none, so the press
/// that follows the wait is not dropped as one on a thing that has just come.
#[doc(alias = "button_waiting")]
pub fn waiting_is_the_button<M: Clone + 'static>(waiting: Node<M>, button: Node<M>) {
    let (mut painter, _) = Painter::start(waiting);
    let patches = painter.paint(button);
    assert!(
        !patches.iter().any(|p| matches!(
            p,
            Patch::Element { .. }
                | Patch::Text { .. }
                | Patch::Foreign { .. }
                | Patch::Block { .. }
                | Patch::Remove { .. }
        )),
        "{patches:?}"
    );
}

/// It reads in order.
///
/// A sentence reads as the words given, one after another, and each of its links takes a thumb.
#[doc(alias = "sentence")]
pub fn sentence_reads_in_order<M>(view: &Node<M>, words: &[&str]) {
    assert_eq!(view.words(), words.concat());
    thumb_size(view);
}

/// The `Required` law: with the chosen value among the options, exactly one is lit, and it has no handler.
///
/// A pick of the lit option changes nothing, so it has no handler.
#[doc(alias = "choice")]
#[doc(alias = "choice_of_lines")]
pub fn required_is_lit_once<M>(view: &Node<M>, options: usize) {
    let mut all = Vec::new();
    elements(view, &mut all);
    let lit: Vec<_> = all
        .iter()
        .filter(|e| e.selected.as_deref() == Some("true"))
        .collect();
    assert_eq!(lit.len(), 1, "{} options are lit", lit.len());
    assert_eq!(
        lit[0].touch.as_ref().map(|_| ()),
        None,
        "the chosen option takes a touch"
    );
    let handled = all
        .iter()
        .filter(|e| e.selected.is_some() && e.touch.is_some())
        .count();
    assert_eq!(handled, options - 1, "{handled} options take a touch");
}

/// An instant on a page is its moment and nothing else: one element with no words and no handler, whose moment reads
/// back. The browser writes the words, so no zone or language reaches the view.
#[doc(alias = "instant")]
pub fn instant_is_its_moment<M>(view: &Node<M>, moment: Moment) {
    let mut all = Vec::new();
    elements(view, &mut all);
    let [e] = all.as_slice() else {
        panic!("an instant is one element, not {}", all.len());
    };
    assert_eq!((e.tag, e.text.as_str()), (partnames::Tag::Time, ""));
    assert!(e.touch.is_none(), "an instant takes a touch");
    let said = e.attrs.iter().find(|(a, _)| *a == Attr::Data("instant"));
    assert_eq!(said.and_then(|(_, v)| Moment::read(v)), Some(moment));
}

/// A code on a page is one picture that a reader without eyes hears as `words`: no words of its own and no handler, and a
/// drawing for the browser. That a camera reads the text back from it is the gallery's test in a browser.
#[doc(alias = "code")]
pub fn code_is_a_named_picture<M>(view: &Node<M>, words: &str) {
    let mut all = Vec::new();
    elements(view, &mut all);
    let [e] = all.as_slice() else {
        panic!("a code is one element, not {}", all.len());
    };
    assert_eq!((e.text.as_str(), e.label.as_deref()), ("", Some(words)));
    assert!(e.touch.is_none(), "a code takes a touch");
    assert!(
        e.attrs.iter().any(|(a, _)| *a == Attr::Data("code")),
        "no drawing"
    );
}

/// `words` are all that `view` says, once to the eye and once to a screen reader. The class `unseen` takes a part from
/// the eye and `inert` takes it from the reader.
#[doc(alias = "seen_only")]
#[doc(alias = "heard_only")]
#[doc(alias = "heard_news")]
pub fn seen_once_and_heard_once<M>(view: &Node<M>, words: &str) {
    fn said<M>(node: &Node<M>, gone: &dyn Fn(&Element<M>) -> bool) -> String {
        match node {
            Node::Element(e) if gone(e) => String::new(),
            Node::Element(e) => e.kids.nodes().map(|kid| said(kid, gone)).collect(),
            Node::Lazy(l) => said(&l.draw(), gone),
            other => other.words(),
        }
    }
    let inert = |e: &Element<M>| e.attrs.iter().any(|(a, _)| *a == Attr::Inert);
    assert_eq!(said(view, &|e| is(e, "unseen")), words, "to the eye");
    assert_eq!(said(view, &inert), words, "to a screen reader");
}

/// Each form that the middle of a bar can show has the one mark before its words, whatever the width chooses.
#[doc(alias = "News")]
#[doc(alias = "Topline")]
pub fn every_form_has_the_mark<M>(view: &Node<M>, forms: usize) {
    let mut all = Vec::new();
    elements(view, &mut all);
    // The elements stand in the order of the page, so what a form begins with comes right after it.
    let drawn: Vec<_> = all
        .windows(2)
        .filter(|two| has(&two[0].class, "news-form"))
        .map(|two| {
            assert!(has(&two[1].class, "news-mark"), "a form without its mark");
            &two[1].attrs
        })
        .collect();
    assert_eq!(drawn.len(), forms, "the forms");
    assert!(drawn.windows(2).all(|two| two[0] == two[1]), "two marks");
}

/// A slider tells only numbers of its track.
///
/// It stands on one too. Each it tells is the one that is the nearest to what the browser said.
#[doc(alias = "slider")]
#[doc(alias = "Track")]
pub fn slider_keeps_to_its_track(view: &Node<Slid>, (low, high, step): (i32, i32, u32), said: i32) {
    let on_track = |n: i32| (low..=high).contains(&n) && low.abs_diff(n).is_multiple_of(step);
    let mut stands = Vec::new();
    view.elements(&mut |_, e| {
        stands.extend(
            e.attrs
                .iter()
                .filter(|(a, _)| *a == Attr::Value)
                .map(|(_, v)| v.clone()),
        );
    });
    let [at] = stands.as_slice() else {
        panic!("a slider has one knob, not {}", stands.len())
    };
    assert!(at.parse().is_ok_and(on_track), "the knob stands at {at}");
    for slid in [Slid::Moves(said), Slid::Rests(said)] {
        let heard = view.answers(&slid.print());
        let [told] = heard.as_slice() else {
            panic!("{} messages for one move", heard.len())
        };
        assert!(on_track(told.at()), "{slid:?} is told as {told:?}");
        assert_eq!(*told, slid.map(|_| told.at()), "a move is told as a rest");
        let off = said.clamp(low, high).abs_diff(told.at());
        assert!(off <= step - off, "{told:?} is not the nearest to {said}");
    }
}

/// A film is a box with its shape before anything loads. In it is the one part that draws it, named by its source, with
/// its label.
#[doc(alias = "film")]
#[doc(alias = "Shape")]
pub fn film_has_its_shape<M>(view: &Node<M>, source: &str, label: &str, shape: &str) {
    let mut all = Vec::new();
    elements(view, &mut all);
    let ([e], Node::Element(film)) = (all.as_slice(), view) else {
        panic!("a film is one element, not {}", all.len());
    };
    assert!(
        e.attrs
            .iter()
            .any(|(a, v)| *a == crate::film::SHAPE && v == shape),
        "no shape"
    );
    let kids: Vec<_> = film.kids.nodes().collect();
    let [Node::Foreign((), part)] = kids.as_slice() else {
        panic!("a film's box holds one part");
    };
    assert_eq!((part.key.as_str(), part.props.as_str()), (source, label));
}

/// Every place that `view` draws on a scale, as its class and what the look reads as `--p`, in order.
#[must_use]
pub fn places<M>(view: &Node<M>) -> Vec<(String, String)> {
    let mut all = Vec::new();
    elements(view, &mut all);
    all.into_iter()
        .filter_map(|e| {
            let at = e
                .attrs
                .into_iter()
                .find(|(a, _)| *a == Attr::Data("prop-p"))?;
            Some((e.class, at.1))
        })
        .collect()
}

/// A line over time is one picture, which a reader without eyes hears as `said`, and it is the same picture when it is
/// put together from its two parts at any moment: `cut` draws it from the two sides of a cut, `whole` in one.
#[doc(alias = "steps")]
pub fn steps_cut_in_two_is_one_line<M: std::fmt::Debug>(
    whole: &Node<M>,
    cut: &Node<M>,
    said: &str,
) {
    assert_eq!(format!("{whole:?}"), format!("{cut:?}"));
    let mut all = Vec::new();
    elements(whole, &mut all);
    let pictures: Vec<_> = all
        .into_iter()
        .filter(|e| e.attrs.contains(&(Attr::Role, "img".to_owned())))
        .map(|e| e.label)
        .collect();
    assert_eq!(pictures, [Some(said.to_owned())]);
}

/// An option of a chip row is pressed exactly when `lit` holds it.
///
/// `lit_in_order` says which are held, for each option in order.
#[doc(alias = "chips")]
pub fn chips_press_what_is_lit<M>(view: &Node<M>, lit_in_order: &[bool]) {
    let mut all = Vec::new();
    elements(view, &mut all);
    let pressed: Vec<bool> = all
        .iter()
        .filter_map(|e| {
            let said = e.attrs.iter().find(|(a, _)| *a == Attr::AriaPressed);
            said.map(|(_, v)| v == "true")
        })
        .collect();
    assert_eq!(pressed, lit_in_order);
}

/// The opening law, in each `Fold`: a button says the fold in `aria-expanded` and names a region in `aria-controls`.
/// Shut, no node has that id and the body was never built; open, one node has it and the body was built once.
///
/// `draw` draws the layout in a fold around a body. The button's `aria-label` is `name`: the name of a drawn header, and
/// none for words, which name themselves. The button holds each of `kept`, the caller's attributes that the opening does
/// not set itself.
#[doc(alias = "Disclosure")]
#[doc(alias = "unfolds")]
pub fn expanded_is_the_fold<M>(
    draw: impl Fn(Fold, &dyn Fn() -> Vec<Node<M>>) -> Node<M>,
    name: Option<&str>,
    kept: &[(Attr, &str)],
) {
    for fold in [Fold::Shut, Fold::Open] {
        let built = Cell::new(0);
        let view = draw(fold, &|| {
            built.set(built.get() + 1);
            Vec::new()
        });
        let mut all = Vec::new();
        elements(&view, &mut all);
        let header = all
            .iter()
            .find(|e| e.expanded.is_some())
            .expect("the view has a header with aria-expanded");
        assert_eq!(header.expanded.as_deref(), Some(fold.aria()));
        assert_eq!(header.label.as_deref(), name);
        assert_eq!(header.kind.as_deref(), Some("button"));
        for &(a, v) in kept {
            assert!(
                header.attrs.iter().any(|(b, w)| *b == a && w == v),
                "the header lost {a:?}"
            );
        }
        let controls = header
            .controls
            .as_deref()
            .expect("the header names its body");
        let regions = all
            .iter()
            .filter(|e| e.id.as_deref() == Some(controls))
            .count();
        let once = match fold {
            Fold::Shut => 0,
            Fold::Open => 1,
        };
        assert_eq!(regions, once, "the region is drawn when open only");
        assert_eq!(built.get(), once, "the body is built when open only");
        assert_eq!(fold.flip().flip(), fold, "two flips are the identity");
    }
}

/// The `menu` law: the view holds one `menu`, and it holds each of its `items` as a `menuitem`, none of them outside it.
#[doc(alias = "action_sheet")]
pub fn menu_holds_its_items<M>(view: &Node<M>, items: usize) {
    let mut menus = Vec::new();
    collect(view, &mut menus, "menu");
    assert_eq!(menus.len(), 1, "the view holds {} menus", menus.len());
    let mut inside = Vec::new();
    collect(menus[0], &mut inside, "menuitem");
    let mut anywhere = Vec::new();
    collect(view, &mut anywhere, "menuitem");
    assert_eq!(inside.len(), items, "the menu holds {} items", inside.len());
    assert_eq!(anywhere.len(), items, "an item lies outside the menu");
}

/// The main act: the page, and each sheet over it, has at most one. [`Body`](crate::Body) holds one act, and a page drawn
/// inside a page would still have two.
#[doc(alias = "Body")]
#[doc(alias = "page")]
#[doc(alias = "Sheet")]
pub fn one_main_act<M>(view: &Node<M>) {
    let mut layers = vec![Place::default()];
    let mut taken = Vec::new();
    view.elements(&mut |place, e| {
        if is(e, "sheet-layer") {
            layers.push(place.clone());
        }
        if is(e, "main") {
            // Parents come before kids, so the last layer that holds the act is the nearest.
            let layer = layers.iter().rposition(|l| place.0.starts_with(&l.0));
            assert!(!taken.contains(&layer), "a second main act at {place}");
            taken.push(layer);
        }
    });
}

/// The nodes of `view` that have the role `role`, each with the nodes under it.
fn collect<'a, M>(view: &'a Node<M>, into: &mut Vec<&'a Node<M>>, role: &str) {
    if let Node::Element(e) = view {
        if e.attrs.iter().any(|(a, v)| *a == Attr::Role && v == role) {
            into.push(view);
        }
        for kid in e.kids.nodes() {
            collect(kid, into, role);
        }
    }
}

/// The attributes a control takes from its kind: see `field_is_named_and_said`.
fn keyboard_is_the_kinds(control: &ElementInfo, kind: AnyKind) {
    let given = |a: Attr| {
        control
            .attrs
            .iter()
            .find(|(b, _)| *b == a)
            .map(|(_, v)| v.as_str())
    };
    let keyboard = match kind {
        AnyKind::Keyed(Keyed::Verbatim { case, .. }) => [
            Some("off"),
            Some("off"),
            Some("false"),
            Some(match case {
                Case::AsTyped => "none",
                Case::Capitals => "characters",
            }),
        ],
        AnyKind::Keyed(Keyed::Line { .. } | Keyed::Search { .. } | Keyed::Digits { .. })
        | AnyKind::Unkeyed(_) => [None; 4],
    };
    for (attr, want) in [
        Attr::Autocomplete,
        Attr::Autocorrect,
        Attr::Spellcheck,
        Attr::Autocapitalize,
    ]
    .into_iter()
    .zip(keyboard)
    {
        assert_eq!(
            given(attr),
            want,
            "the control's {attr:?} is not the kind's"
        );
    }
    let digits = matches!(kind, AnyKind::Keyed(Keyed::Digits { .. })).then_some("numeric");
    assert_eq!(
        given(Attr::Inputmode),
        digits,
        "the control's keyboard of digits is not the kind's"
    );
    let most = match kind {
        AnyKind::Keyed(
            Keyed::Line { most }
            | Keyed::Search { most }
            | Keyed::Digits { most }
            | Keyed::Verbatim { most, .. },
        ) => most,
        AnyKind::Unkeyed(_) => None,
    };
    assert_eq!(
        given(Attr::Maxlength).map(str::to_owned),
        most.map(|most| most.to_string()),
        "the control's maxlength is not the kind's"
    );
}

/// The `Field` law: one label names the one control; a refusal is marked on it, named by it, drawn once.
///
/// A field that is not refused has no mark and no words of the kind. The control shows
/// `prompt` as its placeholder, and a `Search` without one shows its label; no other element shows a placeholder. A `Verbatim` kind sets the
/// four keyboard attributes its `case` says, and every other kind sets none of them. A one-line kind sets `maxlength` to its
/// limit where it has one, and no other kind sets it.
#[doc(alias = "field")]
pub fn field_is_named_and_said<M>(
    view: &Node<M>,
    said: &Said,
    prompt: Option<&str>,
    kind: AnyKind,
) {
    let mut all = Vec::new();
    elements(view, &mut all);
    let labels: Vec<_> = all
        .iter()
        .filter(|e| e.tag == partnames::Tag::Label)
        .collect();
    let [label] = labels.as_slice() else {
        panic!("the view has {} labels, not one", labels.len())
    };
    assert!(!label.text.is_empty(), "the label has no words");
    let name = label
        .named_by
        .as_deref()
        .expect("the label names a control");
    let controls: Vec<_> = all
        .iter()
        .filter(|e| e.id.as_deref() == Some(name))
        .collect();
    let [control] = controls.as_slice() else {
        panic!("{} elements have the id the label names", controls.len())
    };
    let shown = control.placeholder.as_deref();
    match (prompt, kind) {
        (None, AnyKind::Keyed(Keyed::Search { .. })) => assert!(
            shown.is_some_and(|shown| !shown.is_empty() && label.text.starts_with(shown)),
            "a search without a prompt does not say its label"
        ),
        (_, AnyKind::Keyed(_) | AnyKind::Unkeyed(_)) => {
            assert_eq!(shown, prompt, "the prompt is not the placeholder");
        }
    }
    assert_eq!(
        all.iter().filter(|e| e.placeholder.is_some()).count(),
        usize::from(shown.is_some()),
        "a placeholder is drawn outside the control"
    );
    keyboard_is_the_kinds(control, kind);
    let described: Vec<_> = control
        .described_by
        .iter()
        .flat_map(|ids| ids.split_whitespace())
        .map(|id| all.iter().find(|e| e.id.as_deref() == Some(id)))
        .collect();
    assert!(
        described.iter().all(Option::is_some),
        "the control is described by an element that is not in the view"
    );
    match said {
        Said::Quiet => assert_eq!(
            control.invalid, None,
            "a field that is not refused is marked"
        ),
        Said::Unfit(refusal) | Said::Refused(refusal) => {
            assert_eq!(control.invalid.as_deref(), Some("true"));
            let named = described
                .iter()
                .flatten()
                .filter(|e| e.text == *refusal)
                .count();
            assert_eq!(
                named, 1,
                "the refusal is named by the control {named} times"
            );
            let drawn = all.iter().filter(|e| e.text == *refusal).count();
            assert_eq!(drawn, 1, "the refusal is drawn {drawn} times");
        }
    }
}

/// An entry is its field, and beside it one button that a reader hears as "Remove" and what the field holds.
#[doc(alias = "entry")]
pub fn entry_names_what_it_removes<M: Clone + PartialEq + Debug>(view: &Node<M>, holds: &str) {
    let mut buttons = Vec::new();
    view.elements(&mut |_, e| {
        if e.tag == partnames::Tag::Button {
            buttons.push(e.kids.nodes().map(Node::words).collect::<String>());
        }
    });
    assert_eq!(buttons, [format!("Remove {holds}")]);
}

/// Optic law: every key an optic names has a focus, and no key is named twice.
pub fn keys_have_foci<A, O: Optic<A>>(optic: &O, a: &A) {
    let keys = optic.keys(a);
    assert!(keys.iter().all(|k| optic.at(a, k).is_some()));
    let mut once = keys.clone();
    once.sort();
    once.dedup();
    assert_eq!(once.len(), keys.len(), "a key is named twice: {keys:?}");
}

/// Put-get: what is written at a key is what is read there.
pub fn put_get<A, O>(optic: &O, mut a: A, key: &O::Key, focus: &O::Focus)
where
    O: Put<A>,
    O::Focus: Clone + PartialEq + Debug,
{
    if let Some(at) = optic.at_mut(&mut a, key) {
        *at = focus.clone();
        assert_eq!(optic.at(&a, key), Some(focus));
    }
}

/// Get-put: writing back what is read changes nothing.
pub fn get_put<A, O>(optic: &O, mut a: A, key: &O::Key)
where
    A: Clone + PartialEq + Debug,
    O: Put<A>,
    O::Focus: Clone,
{
    let before = a.clone();
    if let Some(focus) = optic.at(&a, key).cloned() {
        *optic.at_mut(&mut a, key).expect("the key has a focus") = focus;
    }
    assert_eq!(a, before);
}

/// Put-put: the second write is the only one that shows.
pub fn put_put<A, O>(optic: &O, a: &A, key: &O::Key, first: O::Focus, second: O::Focus)
where
    A: Clone + PartialEq + Debug,
    O: Put<A>,
    O::Focus: Clone,
{
    let (mut twice, mut once) = (a.clone(), a.clone());
    if let Some(at) = optic.at_mut(&mut twice, key) {
        *at = first;
        *optic.at_mut(&mut twice, key).expect("the key has a focus") = second.clone();
        *optic.at_mut(&mut once, key).expect("the key has a focus") = second;
        assert_eq!(twice, once);
    }
}

/// A write at one key leaves every other key's focus as it was.
pub fn put_leaves_other_keys<A, O>(optic: &O, mut a: A, key: &O::Key, focus: &O::Focus)
where
    O: Put<A>,
    O::Focus: Clone + PartialEq + Debug,
{
    let others: Vec<_> = optic
        .keys(&a)
        .into_iter()
        .filter(|k| k != key)
        .map(|k| (optic.at(&a, &k).cloned(), k))
        .collect();
    if let Some(at) = optic.at_mut(&mut a, key) {
        *at = focus.clone();
    }
    for (was, k) in others {
        assert_eq!(optic.at(&a, &k).cloned(), was, "key {k:?} changed");
    }
}

/// Prism law: what is built from a focus has that focus.
pub fn preview_of_review<A, P: Prism<A>>(prism: &P, focus: &P::Focus)
where
    P::Focus: Clone + PartialEq + Debug,
{
    assert_eq!(prism.at(&prism.review(focus.clone()), &()), Some(focus));
}

/// Prism law: a whole that has a focus is what is built from it.
pub fn review_of_preview<A, P: Prism<A>>(prism: &P, a: &A)
where
    A: PartialEq + Debug,
    P::Focus: Clone,
{
    if let Some(focus) = prism.at(a, &()) {
        assert_eq!(&prism.review(focus.clone()), a);
    }
}

/// The stillness and gap law of `over` for one key: after `scramble` writes anything about the other keys, the
/// row of `key` draws the same node under the same name and the same mark, so its draw patches nothing.
pub fn over_is_still<A, O, C>(
    optic: &O,
    a: &A,
    key: &O::Key,
    now: u64,
    part: Draw<O::Key, O::Focus, (), C>,
    scramble: impl Fn(&mut A, &O::Key),
) where
    A: Clone,
    O: Optic<A>,
    O::Key: Hash + 'static,
    O::Focus: Clone + Hash,
    C: Debug + Clone + 'static,
{
    let name = |k: &O::Key| format!("{k:?}");
    let row = |a: &A| {
        over(optic, a, now, &(), part, name, |_, c| c)
            .draw()
            .into_iter()
            .find(|(n, _)| *n == name(key))
            .map(|(n, node)| (n, format!("{:?}", Painter::start(node))))
    };
    let mut scrambled = a.clone();
    scramble(&mut scrambled, key);
    assert_eq!(row(a), row(&scrambled));
    assert_eq!(optic.mark(a, key, now), optic.mark(&scrambled, key, now));
}

/// A lazy list draws what a plain one draws. `lists` are drawn one after another, each in the place of the one before,
/// so a row is drawn or left as it was. In the place of the last, the same rows drawn at once, by calling `part`,
/// patch nothing, and a press on any element says the same before and after.
pub fn a_lazy_list_draws_what_a_plain_one_draws<A, O, W, C, M>(
    optic: &O,
    lists: &[(A, u64, W)],
    part: Draw<O::Key, O::Focus, W, C>,
    lift: fn(&O::Key, C) -> M,
) where
    O: Optic<A>,
    O::Key: Hash + 'static,
    O::Focus: Clone + Hash,
    W: Clone + Hash + 'static,
    C: 'static,
    M: Debug + Clone + PartialEq + 'static,
{
    let name = |key: &O::Key| format!("{key:?}");
    let ul = |rows: Vec<(String, Node<M>)>| view! { Ul "rows" => rows };
    let lazy =
        |(a, now, with): &(A, u64, W)| ul(over(optic, a, *now, with, part, name, lift).draw());
    let plain = |(a, now, with): &(A, u64, W)| {
        let keys = optic.keys(a).into_iter();
        ul(keys
            .filter_map(|key| {
                let row = part(&key, optic.at(a, &key)?, optic.mark(a, &key, *now), with);
                Some((name(&key), row.map(move |c| lift(&key, c))))
            })
            .collect())
    };
    let Some((last, before)) = lists.split_last() else {
        return;
    };
    let mut painter = Painter::start(ul(Vec::new())).0;
    let mut elements = 1;
    for list in before.iter().chain([last]) {
        elements += painter.paint(lazy(list)).len();
    }
    let ids = 0..=u32::try_from(elements).expect("fewer patches than ids");
    let said = |painter: &Painter<M>| -> Vec<Option<M>> {
        let press = |id| painter.message(id, On::Click, String::new());
        ids.clone().map(press).collect()
    };
    let lazily = said(&painter);
    let patches = painter.paint(plain(last));
    assert!(patches.is_empty(), "{patches:?}");
    assert_eq!(said(&painter), lazily);
}

/// Composition: the foci of `Then(outer, inner)` are the foci of `inner` in each focus of `outer`, and the mark of
/// a key is the inner optic's mark of the outer focus, so a part sees its own field's writes and no other's.
pub fn then_is_nested<A, O, P>(outer: &O, inner: &P, a: &A, now: u64)
where
    O: Optic<A> + Clone,
    P: Optic<O::Focus> + Clone,
    P::Focus: PartialEq + Debug,
{
    let both = Then(outer.clone(), inner.clone());
    let mut nested = Vec::new();
    for o in outer.keys(a) {
        let focus = outer.at(a, &o).expect("a named key has a focus");
        for i in inner.keys(focus) {
            assert_eq!(both.at(a, &(o.clone(), i.clone())), inner.at(focus, &i));
            assert_eq!(
                both.mark(a, &(o.clone(), i.clone()), now),
                inner.mark(focus, &i, now)
            );
            nested.push((o.clone(), i));
        }
    }
    assert_eq!(both.keys(a), nested);
}

fn drawn<M: Debug>(layout: Layout<M>) -> Vec<(String, String)> {
    layout
        .into_iter()
        .map(|(key, node)| (key, format!("{node:?}")))
        .collect()
}

/// Unit: `empty` before or after a run leaves its views, keys and order as they were.
#[doc(alias = "column")]
#[doc(alias = "halves")]
#[doc(alias = "row")]
#[doc(alias = "stack")]
#[doc(alias = "tiles")]
#[doc(alias = "wide_tiles")]
pub fn layout_unit<M: Clone + Debug>(a: &Layout<M>) {
    assert_eq!(drawn(Layout::empty().then(a.clone())), drawn(a.clone()));
    assert_eq!(drawn(a.clone().then(Layout::empty())), drawn(a.clone()));
}

/// Associativity: three runs join the same however bracketed.
#[doc(alias = "column")]
#[doc(alias = "halves")]
#[doc(alias = "row")]
#[doc(alias = "stack")]
#[doc(alias = "tiles")]
#[doc(alias = "wide_tiles")]
pub fn layout_associates<M: Clone + Debug>(a: &Layout<M>, b: &Layout<M>, c: &Layout<M>) {
    let left = a.clone().then(b.clone()).then(c.clone());
    let right = a.clone().then(b.clone().then(c.clone()));
    assert_eq!(drawn(left), drawn(right));
}

/// An absent view is the unit too.
///
/// A run missing a part is the run without it, so a part that comes or goes renames no other.
#[doc(alias = "column")]
#[doc(alias = "halves")]
#[doc(alias = "row")]
#[doc(alias = "stack")]
#[doc(alias = "tiles")]
#[doc(alias = "wide_tiles")]
pub fn layout_absent_is_nothing<M: Clone + Debug>(parts: &[(String, Node<M>)], absent: usize) {
    let run = |parts: &[(String, Node<M>)], absent| {
        let parts = parts.iter().enumerate();
        parts.fold(Layout::empty(), |run, (i, (key, view))| {
            run.with(key.clone(), (i != absent).then(|| view.clone()))
        })
    };
    let mut others = drawn(run(parts, parts.len()));
    if absent < others.len() {
        others.remove(absent);
    }
    assert_eq!(drawn(run(parts, absent)), others);
}

/// A list, `rows` as a `ul` and `numbered` as an `ol`, has one `li` per part of the run, in order, under the part's key.
#[doc(alias = "rows")]
#[doc(alias = "numbered")]
pub fn a_list_keeps_the_run<M: Clone + Debug>(run: &Layout<M>) {
    keeps_the_run(partnames::Tag::Ul, &rows(run.clone()).into(), run);
    keeps_the_run(partnames::Tag::Ol, &numbered(run.clone()), run);
}

fn keeps_the_run<M: Clone + Debug>(tag: partnames::Tag, list: &Node<M>, run: &Layout<M>) {
    let parts = drawn(run.clone());
    let (drawn_as, keys) = skeleton(list).swap_remove(0);
    assert_eq!(drawn_as, tag);
    assert!(keys.iter().eq(parts.iter().map(|(key, _)| key)));
    let mut items = Vec::new();
    list.elements(&mut |_, e| {
        if e.tag == partnames::Tag::Li {
            items.extend(e.kids.nodes().map(|part| format!("{part:?}")));
        }
    });
    assert!(items.iter().eq(parts.iter().map(|(_, part)| part)));
}

/// A cut list is a prefix of the list.
///
/// Shut, the first `n` rows and the line; open, those, the line, and the rest. A list of `n` rows or fewer is the list.
#[doc(alias = "Rows")]
pub fn first_shows_a_prefix<M: Clone + Debug>(run: &[(String, Node<M>)], n: usize, flip: &M) {
    let list = || rows(run.to_vec());
    let items = |list: &Node<M>| {
        let Node::Element(list) = list else {
            panic!("a list is an element");
        };
        list.kids
            .nodes()
            .map(|item| format!("{item:?}"))
            .collect::<Vec<_>>()
    };
    let whole = Node::from(list());
    let all = items(&whole);
    let [shut, open] = [Fold::Shut, Fold::Open].map(|fold| list().first(n, fold, flip.clone()));
    if all.len() <= n {
        assert_eq!(format!("{shut:?}"), format!("{whole:?}"));
        assert_eq!(format!("{open:?}"), format!("{whole:?}"));
        return;
    }
    let (mut shut, mut open) = (items(&shut), items(&open));
    shut.remove(n);
    open.remove(n);
    assert_eq!(shut, all[..n]);
    assert_eq!(open, all);
}

/// A section is its heading and then its body, which it leaves as it was.
#[doc(alias = "section")]
pub fn section_names_its_body<M: Clone + Debug>(heading: &str, body: &Node<M>) {
    let whole = section(heading, body.clone());
    let mut outer = Vec::new();
    whole.elements(&mut |_, e| {
        if outer.is_empty() {
            outer = e.kids.nodes().cloned().collect();
        }
    });
    let [named, held] = outer.as_slice() else {
        panic!("a heading and a body: {whole:?}");
    };
    assert_eq!(skeleton(named)[0].0, partnames::Tag::H2);
    assert_eq!(named.words(), heading);
    assert_eq!(format!("{held:?}"), format!("{body:?}"));
}

/// A wait is told once: one `status` region, which says `said` and is not itself busy, so that a reader is not held
/// back from it; and one busy element that holds nothing, where the wheel stands.
#[doc(alias = "waiting")]
pub fn a_wait_is_told_once<M>(wait: &Node<M>, said: &str) {
    let (mut told, mut busy) = (Vec::new(), Vec::new());
    wait.elements(&mut |_, e| {
        let has = |attr, value: &str| e.attrs.iter().any(|(a, v)| *a == attr && v == value);
        let words = || e.kids.nodes().map(Node::words).collect::<String>();
        if has(Attr::Role, "status") {
            told.push((words(), has(Attr::Unfinished, "true")));
        }
        if has(Attr::Unfinished, "true") {
            busy.push(words());
        }
    });
    assert_eq!(told, [(said.to_owned(), false)]);
    assert_eq!(busy, [String::new()]);
}

/// Law 5 of a pile: waiting or empty it is one `status` region with words, and with rows it has none.
#[doc(alias = "list")]
#[doc(alias = "grouped")]
pub fn pile_says_why<M>(loading: &Node<M>, empty: &Node<M>, rows: &Node<M>) {
    let statuses = |node: &Node<M>| {
        let mut found = Vec::new();
        node.elements(&mut |_, e| {
            if e.attrs
                .iter()
                .any(|(a, v)| *a == Attr::Role && v == "status")
            {
                found.push(e.kids.nodes().map(Node::words).collect::<String>());
            }
        });
        found
    };
    for node in [loading, empty] {
        let said = statuses(node);
        assert_eq!(said.len(), 1, "one status region: {said:?}");
        assert!(!said[0].trim().is_empty(), "the region has words");
    }
    assert_ne!(statuses(loading), statuses(empty));
    assert!(statuses(rows).is_empty());
}

/// A talk is its messages: a bubble for each, with its words, in their order; "Try again" as often as a message is refused;
/// and one line for all that are late, under the last of them.
#[doc(alias = "talk")]
pub fn talk_is_its_messages<M>(view: &Node<M>, messages: &[(&str, Mark<'_>)]) {
    let count = |of: fn(&Mark<'_>) -> bool| messages.iter().filter(|(_, mark)| of(mark)).count();
    let mut bubbles = Vec::new();
    let (mut again, mut late) = (0, 0);
    view.elements(&mut |_, e| {
        let words = || e.kids.nodes().map(Node::words).collect::<String>();
        if is(e, "bubble") {
            bubbles.push(words());
        }
        again += usize::from(e.tag == partnames::Tag::Button && words() == TRY_AGAIN);
        late += usize::from(e.tag == partnames::Tag::P && words() == STILL_TRYING);
    });
    let words: Vec<&str> = messages.iter().map(|(words, _)| *words).collect();
    assert_eq!(bubbles, words);
    assert_eq!(again, count(|mark| matches!(mark, Mark::Refused { .. })));
    assert_eq!(late, count(|mark| *mark == Mark::StillTrying).min(1));
}

/// Every element's tag and the keys it holds its children under, in the order the elements stand.
fn skeleton<M>(node: &Node<M>) -> Vec<(partnames::Tag, Vec<String>)> {
    let mut found = Vec::new();
    node.elements(&mut |_, e| {
        if ["fact", "when", "instant", "run"]
            .iter()
            .any(|class| is(e, class))
        {
            return;
        }
        let keys = match &e.kids {
            Kids::Plain(_) => Vec::new(),
            Kids::Keyed(_, run) => run.keys().map(str::to_owned).collect(),
        };
        found.push((e.tag, keys));
    });
    found
}

/// Law 6 of a list's item: a mark changes only words, and a time and a fact are words. The elements, their keys, the title, the
/// listeners and the links are the same under every mark, so a write that is slow or refused never moves a part or changes
/// what a tap does.
#[doc(alias = "item")]
#[doc(alias = "list")]
#[doc(alias = "grouped")]
pub fn item_keeps_its_title_and_taps<M: std::fmt::Debug>(
    item: impl Fn(Mark<'_>) -> Node<M>,
    words: &str,
) {
    let quiet = kept(&item(Mark::Quiet));
    assert_eq!(quiet, kept(&item(Mark::StillTrying)));
    assert_eq!(quiet, kept(&item(Mark::Refused { words })));
}

/// What [`item_keeps_its_title_and_taps`] holds still.
#[derive(Debug, PartialEq)]
struct Kept {
    skeleton: Vec<(partnames::Tag, Vec<String>)>,
    title: Option<String>,
    taps: Vec<String>,
}

fn kept<M: std::fmt::Debug>(node: &Node<M>) -> Kept {
    let mut title = None;
    let mut taps = Vec::new();
    node.elements(&mut |_, e| {
        if is(e, "item-title") {
            title = Some(format!("{e:?}"));
        }
        let href = e.attrs.iter().filter(|(a, _)| *a == partnames::Attr::Href);
        taps.extend(href.map(|(_, to)| to.clone()));
        taps.extend(e.on.iter().map(|on| format!("{on:?}")));
    });
    Kept {
        skeleton: skeleton(node),
        title,
        taps,
    }
}
