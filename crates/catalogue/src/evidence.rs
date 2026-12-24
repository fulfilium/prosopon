//! What a page author reads beside an item: the law its test states, the wrong page that its diagnostic refuses, and
//! its worked call. Each comes from a place that is compiled or run, so none can drift without a build failing.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use syn::{Attribute, Expr, Item, ItemFn, Meta, ReturnType, Type};

use crate::catalogue::first_sentence;
use crate::tree::{Tree, attrs};

/// The crate whose functions a page calls, and so the one whose every such function needs a law and a worked call.
pub const SURFACE_CRATE: &str = "components";
/// The module of that crate that holds the laws, and the folder of its wrong pages.
const LAWS_MODULE: &str = "laws";
const CASES: &str = "crates/components/tests/diagnostics";
/// A law and a refusal are one line and longer than a doc, since they say what holds.
pub const LINE_WIDTH: usize = 120;

/// The laws, by the item each is named for with `#[doc(alias = "item")]`, and the aliases that no item has used yet.
pub struct Laws {
    by_item: BTreeMap<String, Vec<String>>,
    unused: BTreeSet<String>,
}

/// A wrong page that is a `trybuild` case: the error it must give, and the line that says what the page does wrong.
struct Case {
    file: String,
    error: String,
    wrong: String,
}

pub struct Evidence {
    laws: Laws,
    /// The first item that each printed line of laws stands under.
    said: BTreeMap<String, String>,
    cases: Vec<Case>,
    used_cases: BTreeSet<String>,
}

impl Evidence {
    pub fn load(root: &Path, tree: &Tree) -> Result<Self, String> {
        let mut by_item: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for module in &tree.mods {
            if module.name != LAWS_MODULE || tree.crates[module.krate].name != SURFACE_CRATE {
                continue;
            }
            for item in &module.items {
                let Item::Fn(f) = item else { continue };
                let Some(law) = first_doc_line(&f.attrs) else {
                    continue;
                };
                let law = first_sentence(&law, LINE_WIDTH);
                for alias in aliases(&f.attrs)? {
                    by_item.entry(alias).or_default().push(law.clone());
                }
            }
        }
        let unused = by_item.keys().cloned().collect();
        Ok(Self {
            laws: Laws { by_item, unused },
            said: BTreeMap::new(),
            cases: cases(&root.join(CASES))?,
            used_cases: BTreeSet::new(),
        })
    }

    /// The laws that name `item`, one line, joined. Laws that an earlier item has whole are said by its name.
    pub fn law(&mut self, item: &str) -> Option<String> {
        self.laws.unused.remove(item);
        let laws = self.laws.by_item.get(item)?.join("; ");
        let first = self
            .said
            .entry(laws.clone())
            .or_insert_with(|| item.to_owned());
        Some(if first == item {
            laws
        } else {
            format!("as `{first}`")
        })
    }

    /// The line of the wrong page that a trait's `on_unimplemented` message answers, when a case does.
    pub fn refuses(&mut self, attrs: &[Attribute]) -> Result<Option<String>, String> {
        let Some(message) = on_unimplemented_message(attrs) else {
            return Ok(None);
        };
        let (head, tail) = message.split_once("{Self}").ok_or_else(|| {
            format!("the message `{message}` has no `{{Self}}` for a case to match")
        })?;
        let found: Vec<&Case> = self
            .cases
            .iter()
            .filter(|c| c.error.starts_with(head) && c.error.ends_with(tail))
            .collect();
        match found.as_slice() {
            [] => Ok(None),
            [one] => {
                self.used_cases.insert(one.file.clone());
                Ok(Some(one.wrong.clone()))
            }
            many => Err(format!(
                "the message `{message}` is the error of several cases: {}",
                many.iter()
                    .map(|c| c.file.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            )),
        }
    }

    /// Fails when a law names no item, or a case refuses no trait: the keys are words, and a typo would hide a line.
    pub fn finish(&self) -> Result<(), String> {
        if let Some(alias) = self.laws.unused.iter().next() {
            return Err(format!(
                "a law in `{LAWS_MODULE}` is named for `{alias}`, which is not an item of the catalogue"
            ));
        }
        match self
            .cases
            .iter()
            .find(|c| !self.used_cases.contains(&c.file))
        {
            Some(c) => Err(format!(
                "the case {} gives `{}`, which no `on_unimplemented` message answers",
                c.file, c.error
            )),
            None => Ok(()),
        }
    }
}

/// A function a page calls: one of `SURFACE_CRATE` that gives a view or a run of views.
pub fn is_surface(f: &ItemFn) -> bool {
    let ReturnType::Type(_, ty) = &f.sig.output else {
        return false;
    };
    let Type::Path(p) = &**ty else { return false };
    p.path
        .segments
        .last()
        .is_some_and(|s| s.ident == "Node" || s.ident == "Layout")
}

/// The first doctest of an item that is written to be run: its lines on one line, without the hidden ones and without
/// what it takes from the crate of the parts, whose section it stands in.
pub fn example(item: &Item) -> Option<String> {
    let mut lines = Vec::new();
    let mut fence = None;
    for text in doc_lines(attrs(item)) {
        let text = text.trim();
        match (&mut fence, text.strip_prefix("```")) {
            (None, Some(info)) => {
                let runs = matches!(info.trim(), "" | "rust");
                fence = Some(runs);
            }
            (Some(runs), Some(_)) => {
                if *runs {
                    return Some(lines.join(" "));
                }
                fence = None;
            }
            (Some(true), None)
                if text != "#"
                    && !text.starts_with("# ")
                    && ![SURFACE_CRATE, "std"]
                        .iter()
                        .any(|known| text.starts_with(&format!("use {known}::"))) =>
            {
                lines.push(text.to_string());
            }
            _ => {}
        }
    }
    None
}

fn doc_lines(attrs: &[Attribute]) -> Vec<String> {
    attrs
        .iter()
        .filter_map(|a| match &a.meta {
            Meta::NameValue(nv) if nv.path.is_ident("doc") => match &nv.value {
                Expr::Lit(syn::ExprLit {
                    lit: syn::Lit::Str(s),
                    ..
                }) => Some(s.value()),
                _ => None,
            },
            _ => None,
        })
        .collect()
}

fn first_doc_line(attrs: &[Attribute]) -> Option<String> {
    doc_lines(attrs)
        .into_iter()
        .next()
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty())
}

fn aliases(attrs: &[Attribute]) -> Result<Vec<String>, String> {
    let mut found = Vec::new();
    for a in attrs.iter().filter(|a| a.path().is_ident("doc")) {
        if let Meta::List(_) = &a.meta {
            a.parse_nested_meta(|m| {
                if m.path.is_ident("alias") {
                    let s: syn::LitStr = m.value()?.parse()?;
                    found.push(s.value());
                }
                Ok(())
            })
            .map_err(|e| format!("a `doc` attribute of a law: {e}"))?;
        }
    }
    Ok(found)
}

fn on_unimplemented_message(attrs: &[Attribute]) -> Option<String> {
    let a = attrs.iter().find(|a| {
        let segs: Vec<_> = a
            .path()
            .segments
            .iter()
            .map(|s| s.ident.to_string())
            .collect();
        segs == ["diagnostic", "on_unimplemented"]
    })?;
    let mut message = None;
    let _ = a.parse_nested_meta(|m| {
        let value: syn::LitStr = m.value()?.parse()?;
        if m.path.is_ident("message") {
            message = Some(value.value());
        }
        Ok(())
    });
    message
}

fn cases(dir: &Path) -> Result<Vec<Case>, String> {
    let mut found = Vec::new();
    let mut files: Vec<_> = fs::read_dir(dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "rs"))
        .collect();
    files.sort();
    for rs in files {
        let name = rs
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        let source = fs::read_to_string(&rs).map_err(|e| format!("{}: {e}", rs.display()))?;
        let wrong = source
            .lines()
            .next()
            .and_then(|l| l.strip_prefix("// "))
            .ok_or_else(|| {
                format!("{name} does not begin with a `// ` line that names the wrong page")
            })?
            .trim()
            .to_string();
        let wrong = first_sentence(&wrong, LINE_WIDTH);
        let stderr = fs::read_to_string(rs.with_extension("stderr"))
            .map_err(|e| format!("{}: {e}", rs.with_extension("stderr").display()))?;
        let error = stderr
            .lines()
            .find_map(|l| l.strip_prefix("error").and_then(|r| r.split_once(": ")))
            .map(|(_, message)| message.trim().to_string())
            .ok_or_else(|| format!("{name} has no error in its .stderr"))?;
        found.push(Case {
            file: name,
            error,
            wrong,
        });
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;
    use syn::parse_quote;

    fn evidence(aliases: &[&str], cases: &[(&str, &str)]) -> Evidence {
        let by_item: BTreeMap<String, Vec<String>> = aliases
            .iter()
            .map(|a| ((*a).to_string(), vec!["a law".to_string()]))
            .collect();
        Evidence {
            laws: Laws {
                unused: by_item.keys().cloned().collect(),
                by_item,
            },
            said: BTreeMap::new(),
            cases: cases
                .iter()
                .map(|(file, error)| Case {
                    file: (*file).to_string(),
                    error: (*error).to_string(),
                    wrong: format!("{file} is wrong"),
                })
                .collect(),
            used_cases: BTreeSet::new(),
        }
    }

    #[test]
    fn the_example_is_the_first_doctest_that_runs_without_its_hidden_lines_and_its_imports_of_the_parts()
     {
        let item: Item = parse_quote! {
            /// Does a thing.
            ///
            /// ```text
            /// not code
            /// ```
            ///
            /// ```
            /// # use hidden::away;
            /// use components::thing;
            /// use std::fmt;
            /// let a = 1;
            /// let b = 2;
            /// ```
            ///
            /// ```
            /// let second = 3;
            /// ```
            pub fn thing() {}
        };
        assert_eq!(example(&item).as_deref(), Some("let a = 1; let b = 2;"));
    }

    #[test]
    fn a_case_answers_the_trait_whose_message_it_ends_like() {
        let attrs: Vec<Attribute> = parse_quote! {
            #[diagnostic::on_unimplemented(message = "`{Self}` is not an optic", label = "no")]
        };
        let mut e = evidence(
            &[],
            &[
                ("a.rs", "`Sheet` is not an optic"),
                ("b.rs", "`Adding` is not a prism"),
            ],
        );
        assert_eq!(e.refuses(&attrs).unwrap().as_deref(), Some("a.rs is wrong"));
        assert!(e.finish().is_err(), "b.rs answers no trait yet");
    }

    #[test]
    fn a_law_that_two_items_share_is_said_once() {
        let mut e = evidence(&["column", "row"], &[]);
        assert_eq!(e.law("column").as_deref(), Some("a law"));
        assert_eq!(e.law("row").as_deref(), Some("as `column`"));
    }

    #[test]
    fn a_law_named_for_no_item_is_an_error() {
        let mut e = evidence(&["button", "buton"], &[]);
        assert_eq!(e.law("button").as_deref(), Some("a law"));
        assert!(e.finish().unwrap_err().contains("buton"));
    }
}
