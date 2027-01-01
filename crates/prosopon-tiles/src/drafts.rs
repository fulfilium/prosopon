//! Words that were typed in a talk and not sent, by page: a fact of the application's own, kept on the device, so they are
//! there whatever becomes of the window (`docs/windows.md`).

use std::collections::BTreeMap;

use prosopon::{Facts, Root, Thing};
use serde::{Deserialize, Serialize};
use viewtree::Whose;

/// The words of each page, and how often they were changed: of two, the later is the one with more changes behind it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Drafts(BTreeMap<String, (u32, String)>);

/// One page's words, as they are kept.
#[derive(Serialize, Deserialize)]
struct Draft {
    unsent: String,
    at: u32,
    words: String,
}

/// # Panics
/// Never: a `Draft` is plain data.
fn thing(page: &str, (at, words): &(u32, String)) -> Thing {
    let draft = Draft {
        unsent: page.into(),
        at: *at,
        words: words.clone(),
    };
    Thing::from(serde_json::to_vec(&draft).expect("plain data is written"))
}

fn root(page: &str, draft: &(u32, String)) -> Root {
    Root::of(Whose::Person, thing(page, draft))
}

impl Drafts {
    /// The words of `page`.
    #[must_use]
    pub fn words(&self, page: &str) -> &str {
        self.0.get(page).map_or("", |(_, words)| words)
    }

    /// The words of `page` are now `words`: the root to keep, which takes the place of the one before.
    #[must_use]
    pub fn typed(&mut self, page: &str, words: String) -> Root {
        let before = self.0.get(page).map(|draft| thing(page, draft));
        let at = self.0.get(page).map_or(1, |(at, _)| at.saturating_add(1));
        let draft = (at, words);
        let mut root = root(page, &draft);
        root.instead = before.iter().map(Thing::name).collect();
        self.0.insert(page.into(), draft);
        root
    }
}

impl Facts for Drafts {
    fn read(thing: &Thing) -> Option<Drafts> {
        let Draft { unsent, at, words } = serde_json::from_slice(thing.bytes()).ok()?;
        Some(Drafts(BTreeMap::from([(unsent, (at, words))])))
    }

    fn join(mut self, other: Drafts) -> Drafts {
        for (page, theirs) in other.0 {
            let ours = self.0.entry(page).or_default();
            if theirs > *ours {
                *ours = theirs;
            }
        }
        self
    }

    fn roots(&self) -> Vec<Root> {
        self.0
            .iter()
            .map(|(page, draft)| root(page, draft))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    fn drafts() -> impl Strategy<Value = Drafts> {
        let draft = (1..4u32, "[ab]{0,2}");
        prop::collection::btree_map("[pq]", draft, 0..3).prop_map(Drafts)
    }

    proptest! {
        #[test]
        fn join_is_a_union(a in drafts(), b in drafts(), c in drafts()) {
            prop_assert_eq!(a.clone().join(b.clone()), b.clone().join(a.clone()));
            prop_assert_eq!(a.clone().join(b.clone()).join(c.clone()), a.clone().join(b.join(c)));
            prop_assert_eq!(a.clone().join(a.clone()), a.clone());
            prop_assert_eq!(a.clone().join(Drafts::default()), a);
        }

        #[test]
        fn the_roots_say_the_value(a in drafts()) {
            let things: Vec<Thing> = a.roots().into_iter().map(|root| root.thing).collect();
            prop_assert_eq!(Drafts::of(&things), a);
        }
    }
}
