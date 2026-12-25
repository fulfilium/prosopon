//! Places on one scale from none to all, which is a [`Share`], along a row ([`Places`]). A place is a box from the start of the scale to the share, which the CSS reads as `--p`.

use viewtree::Attr::{AriaLabel, Class, Data, Role};
use viewtree::node::{El, el};
use viewtree::{Node, Tag};

use crate::Share;

const PLACE: viewtree::Attr = Data("prop-p");

/// What stands at a place on a scale.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sign {
    /// A bar from none to the share.
    Bar,
    /// A bar that the caller says falls short: it is grey, and a reader hears it.
    Short,
    /// A line that the bar is held against.
    Against,
    /// A circle where the bar stood before.
    Before,
}

impl Sign {
    /// The class, which is also the name that a sign keeps between two draws: a bar that falls short is the same bar.
    fn class(self) -> (&'static str, &'static str) {
        match self {
            Sign::Bar => ("bar", "place bar"),
            Sign::Short => ("bar", "place bar short"),
            Sign::Against => ("against", "place against"),
            Sign::Before => ("before", "place before"),
        }
    }

    /// What a reader hears of the sign. A bar's value stands beside it in words.
    fn said(self, at: Share) -> Option<String> {
        let percent = (at.get() * 100.0).round();
        match self {
            Sign::Bar => None,
            Sign::Short => Some("falls short".to_owned()),
            Sign::Against => Some(format!("held against {percent}%")),
            Sign::Before => Some(format!("{percent}% before")),
        }
    }
}

/// Signs on one scale, over one another. A share alone is a bar, and a share that is not known is nothing at all.
///
/// ```
/// use components::{Places, Share, Sign};
/// let known = Places::from(Share::clamped(0.62)).with(Sign::Against, Share::clamped(0.8));
/// assert_eq!(Places::from(None), Places::empty());
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Places(Vec<(Sign, Share)>);

impl Places {
    #[must_use]
    pub fn empty() -> Self {
        Self(Vec::new())
    }

    /// An unknown share adds nothing.
    #[must_use]
    pub fn with(mut self, sign: Sign, share: impl Into<Option<Share>>) -> Self {
        self.0.extend(share.into().map(|share| (sign, share)));
        self
    }

    /// The scale. It is there with no sign too, so a share that comes to be known moves nothing under it.
    pub(crate) fn draw<A>(&self) -> Node<A> {
        let said: Vec<String> = self
            .0
            .iter()
            .filter_map(|(sign, at)| sign.said(*at))
            .collect();
        let scale = el(Tag::Div).set(Class, "scale");
        let scale = if said.is_empty() {
            scale
        } else {
            scale.set(Role, "img").set(AriaLabel, said.join(", "))
        };
        let signs = self.0.iter().enumerate().map(|(n, (sign, at))| {
            let (name, class) = sign.class();
            let same = self.0[..n]
                .iter()
                .filter(|(other, _)| other.class().0 == name);
            (format!("{name}-{}", same.count()), place(class, *at).node())
        });
        scale.named(signs).node()
    }
}

impl From<Share> for Places {
    fn from(share: Share) -> Self {
        Self::empty().with(Sign::Bar, share)
    }
}

impl From<Option<Share>> for Places {
    fn from(share: Option<Share>) -> Self {
        Self::empty().with(Sign::Bar, share)
    }
}

fn place<A>(class: &'static str, at: Share) -> El<A> {
    el(Tag::Div)
        .set(Class, class)
        .set(PLACE, at.get().to_string())
}
