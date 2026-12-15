//! The laws every part obeys, as checks a part's standing test runs over its own views.

use viewtree::node::Element;
use viewtree::{Attr, Node, Painter};

use crate::choice::Choice;
use crate::component::Component;
use crate::disclosure::Fold;
use crate::field::{Case, Kind, Said};
use crate::gesture::DRIVEN;

fn elements<M>(node: &Node<M>, into: &mut Vec<ElementInfo>) {
    node.elements(&mut |_, e| into.push(ElementInfo::of(e)));
}

/// What takes a touch on a node: the gesture that drives it, a handler of the view, or a link.
#[derive(Debug)]
enum Touch {
    Gesture,
    Handler,
    Link,
}

struct ElementInfo {
    tag: viewtree::Tag,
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
        let touch = if attr(DRIVEN).is_some() {
            Some(Touch::Gesture)
        } else if !e.on.is_empty() {
            Some(Touch::Handler)
        } else if e.tag == viewtree::Tag::A && attr(Attr::Href).is_some() {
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

/// Law 1: the draw is idempotent. A second view of one `(State, Lent)` diffs to no patch.
pub fn draw_is_idempotent<'a, C: Component>(state: &C::State, lent: C::Lent<'a>)
where
    C::Lent<'a>: Copy,
{
    let (mut painter, _) = Painter::start(C::view(state, lent));
    let again = painter.paint(C::view(state, lent));
    assert!(again.is_empty(), "a second view painted {again:?}");
}

/// Law 2: the events are closed. Each handler of the view yields an event that `step` takes,
/// and the answers are returned, one list for each handler, for the part's own assertions.
pub fn events_are_taken<'a, C: Component>(state: &C::State, lent: C::Lent<'a>) -> Vec<Vec<C::Out>>
where
    C::State: Clone,
    C::Ev: 'static,
    C::Lent<'a>: Copy,
{
    C::view(state, lent)
        .answers("")
        .into_iter()
        .map(|ev| C::step(&mut state.clone(), lent, ev))
        .collect()
}

/// Law 4: every press answers. Each handler of the view, pressed, makes the part tell its page something or changes
/// what is drawn: see `viewtree::silent_presses_by`. Panics with each press that does not.
pub fn presses_answer<'a, C: Component>(state: &C::State, lent: C::Lent<'a>)
where
    C::State: Clone,
    C::Lent<'a>: Copy,
{
    let silent = viewtree::silent_presses_by(
        "the part",
        state,
        |s| C::view(s, lent),
        |s, ev| C::step(s, lent, ev),
    );
    assert!(
        silent.is_empty(),
        "{}",
        silent
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("\n")
    );
}

/// Law 3: the thumb size. Every node a gesture drives, and everything else that takes a tap, a handler or a link,
/// carries the `tap` class, whose one rule sets `min-height: var(--tap)`.
pub fn thumb_size<M>(node: &Node<M>) {
    let mut all = Vec::new();
    elements(node, &mut all);
    for (e, touch) in all.iter().filter_map(|e| Some((e, e.touch.as_ref()?))) {
        assert!(
            e.class.split_whitespace().any(|c| c == "tap"),
            "a node taking a touch as {touch:?} has class {:?}, not `tap`",
            e.class
        );
    }
}

/// The `Required` law: when the chosen value is among the options, exactly one option is lit, and a
/// pick of it emits nothing.
pub fn required_is_lit_once<T: Clone + PartialEq>(choice: &Choice<T>, chosen: &T) {
    let view = Choice::view(&(), choice);
    let mut all = Vec::new();
    elements(&view, &mut all);
    let lit = all
        .iter()
        .filter(|e| e.selected.as_deref() == Some("true"))
        .count();
    assert_eq!(lit, 1, "{lit} options are lit");
    assert!(
        Choice::step(&mut (), choice, crate::choice::Pick(chosen.clone())).is_empty(),
        "a pick of the chosen emitted something"
    );
}

/// The `Fold` law: `aria-expanded` of the header is the fold, the region the header controls is in the view exactly
/// when the fold is open, and two flips are the identity. The header's `aria-label` is `name`: the name of a drawn
/// header, and none for words, which name themselves. The header is a `button`, and holds each of `kept`, the caller's
/// attributes that the disclosure does not set itself.
pub fn expanded_is_the_fold<M>(
    view: &Node<M>,
    fold: Fold,
    name: Option<&str>,
    kept: &[(Attr, &str)],
) {
    let mut all = Vec::new();
    elements(view, &mut all);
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
    let region = all.iter().any(|e| e.id.as_deref() == Some(controls));
    assert_eq!(
        region,
        fold == Fold::Open,
        "the body is drawn when open only"
    );
    assert_eq!(fold.flip().flip(), fold, "two flips are the identity");
}

/// The `menu` law: the view holds one `menu`, and it holds each of its `items` as a `menuitem`, none of them outside it.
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

/// The attributes a control takes from its `Kind`: see `field_is_named_and_said`.
fn keyboard_is_the_kinds(control: &ElementInfo, kind: Kind) {
    let given = |a: Attr| {
        control
            .attrs
            .iter()
            .find(|(b, _)| *b == a)
            .map(|(_, v)| v.as_str())
    };
    let keyboard = match kind {
        Kind::Verbatim { case, .. } => [
            Some("off"),
            Some("off"),
            Some("false"),
            Some(match case {
                Case::AsTyped => "none",
                Case::Capitals => "characters",
            }),
        ],
        Kind::Line { .. } | Kind::Lines { .. } | Kind::Search { .. } | Kind::Day { .. } => {
            [None; 4]
        }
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
    let most = match kind {
        Kind::Line { most } | Kind::Search { most } | Kind::Verbatim { most, .. } => most,
        Kind::Lines { .. } | Kind::Day { .. } => None,
    };
    assert_eq!(
        given(Attr::Maxlength).map(str::to_owned),
        most.map(|most| most.to_string()),
        "the control's maxlength is not the kind's"
    );
}

/// The `Field` law: one label names the one control, which has words under it; a refusal is marked on the control,
/// named by it, and drawn once, and a field that is not refused has no mark and no words of the kind. The control shows
/// `prompt` as its placeholder, and no element shows a placeholder where there is no prompt. A `Verbatim` kind sets the
/// four keyboard attributes its `case` says, and every other kind sets none of them. A one-line kind sets `maxlength` to its
/// limit where it has one, and no other kind sets it.
pub fn field_is_named_and_said<M>(view: &Node<M>, said: &Said, prompt: Option<&str>, kind: Kind) {
    let mut all = Vec::new();
    elements(view, &mut all);
    let labels: Vec<_> = all
        .iter()
        .filter(|e| e.tag == viewtree::Tag::Label)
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
    assert_eq!(
        control.placeholder.as_deref(),
        prompt,
        "the prompt is not the placeholder"
    );
    assert_eq!(
        all.iter().filter(|e| e.placeholder.is_some()).count(),
        usize::from(prompt.is_some()),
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
        Said::Refused(refusal) => {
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
