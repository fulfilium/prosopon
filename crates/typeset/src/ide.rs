//! What an editor asks of Typst: the colour of each span of a source, what could go at the cursor, and what is under it.
//! Every offset it takes or gives is UTF-16, as a browser counts.

use serde::Serialize;
use typst::World;
use typst::syntax::{LinkedNode, Side, Source, Tag, highlight as tag_of};
use typst_ide::{Completion, CompletionKind, IdeWorld, Tooltip};
use typst_layout::PagedDocument;

use crate::Typesetter;
use crate::offsets::Offsets;
use crate::world::Compilation;

impl IdeWorld for Compilation<'_> {
    fn upcast(&self) -> &dyn World {
        self
    }
}

/// A span of a source that is one kind of syntax, `tag` being Typst's own CSS class for it (`typ-key`, `typ-str`, ...).
#[derive(Serialize, PartialEq, Debug)]
pub struct Highlight {
    pub from: usize,
    pub to: usize,
    pub tag: &'static str,
}

/// The spans of `source`, sorted and not overlapping, each leaf taking the tag of the innermost tagged node it sits in.
#[must_use]
pub fn highlight(source: &str) -> Vec<Highlight> {
    fn walk(
        node: &LinkedNode,
        inherited: Option<&'static str>,
        offsets: &Offsets,
        out: &mut Vec<Highlight>,
    ) {
        let tag = tag_of(node).map(Tag::css_class).or(inherited);
        if node.children().len() == 0 {
            let range = node.range();
            if let (Some(tag), false) = (tag, range.is_empty()) {
                let (from, to) = (offsets.utf16(range.start), offsets.utf16(range.end));
                match out.last_mut() {
                    Some(last) if last.tag == tag && last.to == from => last.to = to,
                    _ => out.push(Highlight { from, to, tag }),
                }
            }
        }
        for child in node.children() {
            walk(&child, tag, offsets, out);
        }
    }
    let source = Source::detached(source);
    let offsets = Offsets::of(source.text());
    let mut spans = Vec::new();
    walk(&LinkedNode::new(source.root()), None, &offsets, &mut spans);
    spans
}

#[derive(Serialize, PartialEq, Debug)]
pub struct Item {
    pub label: String,
    pub kind: CompletionKind,
    /// The text to insert, with the snippet's placeholders taken out.
    pub insert: String,
    /// Where the cursor goes in `insert` (UTF-16): at the first placeholder, or at the end.
    pub cursor: usize,
    pub detail: Option<String>,
}

#[derive(Serialize, PartialEq, Debug)]
pub struct Completions {
    /// The UTF-16 offset the items replace from, up to the cursor.
    pub from: usize,
    pub items: Vec<Item>,
}

#[derive(Serialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum HoverKind {
    Text,
    Code,
}

#[derive(Serialize, PartialEq, Eq, Debug)]
pub struct Hover {
    pub kind: HoverKind,
    pub text: String,
}

/// A completion's `apply` is snippet syntax: `${name}` is a placeholder and `${}` an empty one. A text area has no
/// placeholders, so they are taken out and the cursor goes where the first one was.
fn unsnippet(apply: &str) -> (String, usize) {
    let units = |text: &str| text.encode_utf16().count();
    let mut text = String::new();
    let mut cursor = None;
    let mut rest = apply;
    while let Some((before, after)) = rest.split_once("${") {
        let Some((_, after)) = after.split_once('}') else {
            break;
        };
        text.push_str(before);
        cursor.get_or_insert(units(&text));
        rest = after;
    }
    text.push_str(rest);
    let end = units(&text);
    (text, cursor.unwrap_or(end))
}

fn item(completion: Completion) -> Item {
    let apply = completion
        .apply
        .as_deref()
        .unwrap_or(completion.label.as_str());
    let (insert, cursor) = unsnippet(apply);
    Item {
        label: completion.label.to_string(),
        kind: completion.kind,
        insert,
        cursor,
        detail: completion.detail.map(|detail| detail.to_string()),
    }
}

/// Typst offers everything that fits the place and leaves matching what was typed to the editor. Here: the labels that start
/// with it first, then those that contain it, ignoring case, each in Typst's order.
fn narrowed(completions: Vec<Completion>, typed: &str) -> Vec<Completion> {
    let typed = typed.to_lowercase();
    let (mut starts, rest): (Vec<_>, Vec<_>) = completions
        .into_iter()
        .filter(|c| c.label.to_lowercase().contains(&typed))
        .partition(|c| c.label.to_lowercase().starts_with(&typed));
    starts.extend(rest);
    starts
}

impl Typesetter {
    /// The world that reads the file at `path`, and that file's parse.
    fn reading(&self, path: &str) -> Result<(Compilation<'_>, Source), String> {
        let world = self.project.world(path)?;
        let source = world.source(world.main()).map_err(|e| e.to_string())?;
        Ok((world, source))
    }

    /// What could go at `cursor` (UTF-16) in the file at `path`, which was set; `None` where nothing completes there.
    /// `explicit` is a request the reader made (Ctrl+Space) and not one that typing implied, and widens what is offered.
    pub fn complete(
        &self,
        path: &str,
        cursor: usize,
        explicit: bool,
    ) -> Result<Option<Completions>, String> {
        let (world, source) = self.reading(path)?;
        let offsets = Offsets::of(source.text());
        let at = offsets.byte(cursor);
        let found = typst_ide::autocomplete(&world, None::<&PagedDocument>, &source, at, explicit);
        Ok(found.map(|(from, completions)| {
            let typed = source.text().get(from..at).unwrap_or_default();
            Completions {
                from: offsets.utf16(from),
                items: narrowed(completions, typed).into_iter().map(item).collect(),
            }
        }))
    }

    /// What the thing at `cursor` (UTF-16) in the file at `path` is, which was set; `None` where it is nothing.
    pub fn hover(&self, path: &str, cursor: usize) -> Result<Option<Hover>, String> {
        let (world, source) = self.reading(path)?;
        let at = Offsets::of(source.text()).byte(cursor);
        let tooltip = typst_ide::tooltip(&world, None::<&PagedDocument>, &source, at, Side::After);
        Ok(tooltip.map(|tooltip| match tooltip {
            Tooltip::Text(text) => Hover {
                kind: HoverKind::Text,
                text: text.to_string(),
            },
            Tooltip::Code(text) => Hover {
                kind: HoverKind::Code,
                text: text.to_string(),
            },
        }))
    }
}

/// `value` as JSON, `null` for none: what JavaScript is given.
pub fn json<T: Serialize>(value: &Option<T>) -> Result<String, String> {
    serde_json::to_string(value).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use crate::{Library, Typesetter};

    use super::{highlight, unsnippet};

    /// The law: the spans are sorted, do not overlap and are in UTF-16 units, over text that is not ASCII.
    #[test]
    fn highlighting_is_sorted_disjoint_and_in_units() {
        let source = "#let ü = \"x😀\"";
        let spans = highlight(source);
        assert!(spans.windows(2).all(|w| w[0].to <= w[1].from));
        let units = source.encode_utf16().count();
        assert!(spans.iter().all(|s| s.from < s.to && s.to <= units));
        assert!(spans.iter().any(|s| s.tag == "typ-key"));
        assert!(spans.iter().any(|s| s.tag == "typ-str" && s.to == units));
    }

    #[test]
    fn a_snippet_loses_its_placeholders() {
        assert_eq!(unsnippet("heading(${})"), ("heading()".to_owned(), 8));
        assert_eq!(unsnippet("${lhs} + ${rhs}"), (" + ".to_owned(), 0));
        assert_eq!(unsnippet("plain"), ("plain".to_owned(), 5));
        assert_eq!(unsnippet("é${}"), ("é".to_owned(), 1));
    }

    fn labels(library: Library, typed: &str) -> Vec<String> {
        let mut typesetter = Typesetter::new(library);
        typesetter.set_file("/edit.typ", typed).expect("a path");
        let at = typed.encode_utf16().count();
        let found = typesetter.complete("/edit.typ", at, true).expect("a path");
        found
            .map(|c| c.items.into_iter().map(|item| item.label).collect())
            .unwrap_or_default()
    }

    /// The closed library's law reaches the editor: it offers no name the library withholds.
    #[test]
    fn the_closed_library_offers_no_name_it_withholds() {
        let offered = |library| labels(library, "#plug").contains(&"plugin".to_owned());
        assert!(offered(Library::Open));
        assert!(!offered(Library::Closed));
    }
}
