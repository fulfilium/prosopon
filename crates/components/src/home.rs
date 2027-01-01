use std::collections::{BTreeMap, BTreeSet};

use partnames::Attr::{AriaExpanded, AriaLabel, Class, Data, Href, Role, Type};
use partnames::node::{el, text};
use partnames::{Node, Tag, view};
use prodrome_json::FromJson;
use serde::{Deserialize, Serialize};

use crate::catalogue::Catalogued;
use crate::disclosure::Fold;
use crate::label::Count;
use crate::senses::heard_only;

/// A page: its name and address.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, FromJson)]
pub struct Listed {
    pub name: String,
    pub href: String,
}

/// An application.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, FromJson)]
pub struct Application {
    pub name: String,
    pub href: String,
    pub panel: Panel,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, FromJson)]
pub enum Panel {
    /// The name alone, as of the settings.
    None,
    /// A few of its things, and how many there are.
    Things { count: Count, things: Vec<Listed> },
}

/// An open page.
///
/// `under` is the `href` of the application that it is one of.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, FromJson)]
pub struct Opened {
    pub under: String,
    pub page: Listed,
}

/// What a screen reader says after the name of a page that is open.
const OPEN: &str = ", open";

/// The applications, with dots on what is open.
///
/// One element in two places: a column at the side of a screen wider than high, else a bar of one row whose first button
/// shows the same column over the screen, which `over` says. The bar names the applications that have things. Nothing says
/// which one the person is in: the order of `opened` changes nothing.
/// ```
/// use components::{Fold, home};
/// home::<()>("Applications", &[], &[], Fold::Shut, ());
/// ```
#[must_use]
pub fn home<A: Clone + 'static>(
    said: &str,
    applications: &[Application],
    opened: &[Opened],
    over: Fold,
    press: A,
) -> Node<A> {
    let pages: BTreeSet<&str> = opened.iter().map(|o| o.page.href.as_str()).collect();
    let open = |a: &Application| opened.iter().any(|o| o.under == a.href);
    let names: Vec<Node<A>> = applications
        .iter()
        .filter(|a| matches!(a.panel, Panel::Things { .. }))
        .map(|a| link("home-name", &a.href, open(a), [words(&a.name)]))
        .collect();
    let sections: Vec<Node<A>> = applications
        .iter()
        .map(|a| section(a, opened, &pages, open(a)))
        .collect();
    let shown = match over {
        Fold::Shut => ("false", None),
        Fold::Open => ("true", Some("")),
    };
    let button = el(Tag::Button)
        .set(Class, "home-button tap")
        .set(Type, "button")
        .set(AriaLabel, "Home")
        .set(AriaExpanded, shown.0)
        .click(press)
        .child(crate::senses::seen_only(
            el(Tag::Span).set(Class, "home-house"),
        ));
    el(Tag::Div)
        .set(Class, "home")
        .set(Role, "group")
        .set(AriaLabel, said)
        .set(Data("over"), shown.1)
        .child(view! { Div "home-bar" [button.node(), view! { Div "home-names" [names] }] })
        .child(view! { Div "home-panels" [sections] })
        .node()
}

fn words<A>(name: &str) -> Node<A> {
    view! { Span "home-words" [text(name)] }
}

fn link<A>(
    class: &str,
    href: &str,
    open: bool,
    kids: impl IntoIterator<Item = Node<A>>,
) -> Node<A> {
    let mut kids: Vec<Node<A>> = kids.into_iter().collect();
    kids.extend(open.then(|| heard_only(OPEN)));
    el(Tag::A)
        .set(Class, format!("{class} tap"))
        .set(Href, href)
        .set(Data("open"), open.then_some(""))
        .child(kids)
        .node()
}

/// An application's name and count, and its things: the few it gives, in their order.
///
/// An open page that is not among them takes the place of the last of them that is shut, and the others stay where they
/// are. So a list below moves only where more of one application's pages are open than it gives things.
fn section<A>(a: &Application, opened: &[Opened], pages: &BTreeSet<&str>, open: bool) -> Node<A> {
    let (count, few): (Option<&Count>, &[Listed]) = match &a.panel {
        Panel::None => (None, &[]),
        Panel::Things { count, things } => (Some(count), things),
    };
    let mut head = vec![words(&a.name)];
    head.extend(count.map(Count::node));
    let mut more: Vec<&Listed> = opened
        .iter()
        .filter(|o| o.under == a.href)
        .map(|o| &o.page)
        .filter(|p| p.href != a.href && !few.iter().any(|t| t.href == p.href))
        .collect();
    more.sort_by(|x, y| x.href.cmp(&y.href));
    // The places the others take: the last shut ones, one each.
    let shut = few.iter().filter(|t| !pages.contains(t.href.as_str()));
    let mut places: Vec<&str> = shut
        .rev()
        .take(more.len())
        .map(|t| t.href.as_str())
        .collect();
    places.reverse();
    let takes: BTreeMap<&str, &Listed> = places.into_iter().zip(more.iter().copied()).collect();
    let things: Vec<Node<A>> = few
        .iter()
        .map(|t| takes.get(t.href.as_str()).copied().unwrap_or(t))
        .chain(more.iter().skip(takes.len()).copied())
        .map(|t| {
            let here = pages.contains(t.href.as_str());
            link("home-thing", &t.href, here, [words(&t.name)])
        })
        .collect();
    view! { Div "home-app" [link("home-head", &a.href, open, head), things] }
}

fn listed(name: &str, path: &str) -> Listed {
    Listed {
        name: name.into(),
        href: format!("#/{path}"),
    }
}

/// A column with a few things open, shut and shown.
#[must_use]
pub(crate) fn catalogue() -> Vec<Catalogued> {
    let thing = |name: &str| listed(name, &name.replace(' ', "-"));
    let app = |name: &str, count: usize, things: &[&str]| Application {
        name: name.into(),
        href: format!("#/{name}"),
        panel: Panel::Things {
            count: Count {
                shown: count.to_string(),
                said: format!("{count} of them"),
            },
            things: things.iter().map(|t| thing(t)).collect(),
        },
    };
    let applications = [
        app("Notes", 7, &["Ferry times", "A list of songs"]),
        app("Letters", 3, &["The telescope"]),
        Application {
            name: "Settings".into(),
            href: "#/Settings".into(),
            panel: Panel::None,
        },
    ];
    let at = |under: &str, page: Listed| Opened {
        under: format!("#/{under}"),
        page,
    };
    let opened = [
        at("Notes", listed("Notes", "Notes")),
        at("Notes", thing("Ferry times")),
        at("Letters", thing("A letter out of sight")),
    ];
    let drawn = |over| home("Applications", &applications, &opened, over, ());
    crate::catalogue::states(
        "home",
        [("shut", drawn(Fold::Shut)), ("open", drawn(Fold::Open))],
    )
}
