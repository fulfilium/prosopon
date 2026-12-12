//! The names of a store's objects, read from the listing its host gave: `index.json`, or GitHub's tree listing.

use prodrome::event::Hash;
use serde::Deserialize;

use crate::address::Github;
use crate::bounds;

/// Whether the host says its listing stopped short of the whole.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Cut {
    #[default]
    Whole,
    Short,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Names {
    pub hashes: Vec<Hash>,
    pub cut: Cut,
}

impl Names {
    fn bounded(hashes: Vec<Hash>, cut: Cut, from: &str) -> Result<Self, String> {
        if hashes.len() > bounds::OBJECTS {
            return Err(format!(
                "{from} names {} objects, and the page reads at most {}",
                hashes.len(),
                bounds::OBJECTS
            ));
        }
        Ok(Names { hashes, cut })
    }

    /// The array of an `index.json`.
    pub fn of_index(names: Vec<String>) -> Result<Self, String> {
        let hashes = names
            .into_iter()
            .map(|name| {
                Hash::new(name.clone()).map_err(|_| format!("{name:?} is not an object's name"))
            })
            .collect::<Result<Vec<_>, _>>()?;
        Names::bounded(hashes, Cut::Whole, "index.json")
    }

    /// GitHub's tree listing, read for the files `<dir>/objects/<name>.py` of `store`.
    pub fn of_tree(store: &Github, listing: &[u8]) -> Result<Self, String> {
        let tree: Tree = serde_json::from_slice(listing)
            .map_err(|e| format!("the GitHub listing could not be read as JSON ({e})"))?;
        let prefix = store.objects_path();
        let hashes: Vec<Hash> = tree
            .tree
            .iter()
            .filter(|file| file.kind == "blob")
            .filter_map(|file| file.path.strip_prefix(&prefix)?.strip_suffix(".py"))
            .filter_map(|name| Hash::new(name.to_owned()).ok())
            .collect();
        let cut = if tree.truncated {
            Cut::Short
        } else {
            Cut::Whole
        };
        if hashes.is_empty() {
            return Err(match cut {
                Cut::Short => format!(
                    "GitHub cut its listing short before it reached {prefix}: add an index.json to the store"
                ),
                Cut::Whole => format!("the repository has no objects under {prefix}"),
            });
        }
        Names::bounded(hashes, cut, "the GitHub listing")
    }
}

#[derive(Deserialize)]
struct Tree {
    tree: Vec<File>,
    #[serde(default)]
    truncated: bool,
}

#[derive(Deserialize)]
struct File {
    path: String,
    #[serde(rename = "type")]
    kind: String,
}
