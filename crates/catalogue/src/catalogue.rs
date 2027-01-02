//! The text of the catalogue: for each listed crate, the public items under the module a user names them by.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt::Write as _;
use std::path::Path;

use syn::{
    Attribute, Expr, Field, FieldMutability, Fields, ImplItem, Item, ItemFn, ItemTrait, TraitItem,
    TraitItemConst, TraitItemFn, Type, Visibility, parse_quote,
};

use crate::evidence::{Evidence, SURFACE_CRATE, example, is_surface};
use crate::tree::{Binding, Target, Tree, attrs, derive_name, is_doc_hidden, item_name};

/// The catalogue goes into a prompt, so it stays under this many bytes.
const LIMIT: usize = 120_000;

/// What the components section, the worked pages and the order of a page may take together.
const COMPONENTS_LIMIT: usize = 48_000;

/// The files that the catalogue shows in full: pages that the surface crate compiles, then an application's manifest,
/// the script that mounts it, and the declaration of its module, which `tsc` compiles. [`ORDER`] says what its `index.html` has.
const PAGES: [&str; 6] = [
    "crates/components/examples/about.rs",
    "crates/components/examples/keyed_list.rs",
    "crates/components/examples/shared_list.rs",
    "crates/prosopon-recipes/Cargo.toml",
    "web/src/recipes/main.ts",
    "web/src/recipes/recipes.d.ts",
];
/// The order a page is written in, for the reader of a page and for a brief.
const ORDER: &str = "\n## The order of a page\n\n\
    1. data: a `#[derive(Parts)]` state, each field placed `view`, `device` or `shared`\n\
    2. reads: `read`, `map`, `zip`, `read_after`, `head` and `page`, with `question!` naming each question\n\
    3. view: leaves and layouts (`label`, `button`, `field`, `checkbox`, `item`, `row`, `column`) in `shell::page`\n\
    4. acts: an `Act` sum, answered by `Page::act` with an `Update`\n\
    5. libraries: `lists` (`list`, `grouped`), `talk` and `shell`\n\
    6. inside: `over`, the optics and the laws\n\n\
    A page or a sheet has one main act, in its `Body::Acting`, or beside a field in `Body::Writing`; every `button` is quiet.\n\n\
    An application `<app>` is the crate `crates/prosopon-<app>` (`cdylib` and `rlib`, a member of the workspace),\n\
    which exports the page with `viewtree::export_element!` and a demo's `Office`; `web/src/<app>/main.ts`, with `<app>.d.ts` for that module;\n\
    and `web/<app>/index.html`, which has a `lang`, `charset=\"utf-8\"` and a `viewport` of `width=device-width, initial-scale=1`,\n\
    links `tokens.css` and `components.css`, and loads `./main.js` as a module over `<div id=\"root\">`. Add the name to `names` and `assets` in `flake.nix`. `web/run.sh <app>` builds and serves it.\n\n\
    Without the flake, with `esbuild` and `node` on PATH:\n\n\
    ```sh\n\
    cargo build --release --target wasm32-unknown-unknown -p prosopon-<app>\n\
    wasm-bindgen --target web --out-dir <wasm>/web --out-name <app> target/wasm32-unknown-unknown/release/prosopon_<app>.wasm\n\
    PROSOPON_WASM=<wasm> PROSOPON_ASSETS=<empty dir> web/run.sh <app> build <site>\n\
    PROSOPON_CHROMIUM=<chromium> scripts/web-test.sh web/e2e/<app>.test.ts\n\
    ```\n\n\
    The scene there serves the built page with `serveSite(\"<site>\")`; `serve(\"<app>\")` builds with nix.\n\n\
    Once drawn, the runtime drops a press on a control that came or moved in the last 500 ms, so a list may close\n\
    up at once when a row leaves. A keyboard's press always counts.\n";

fn worked_pages(root: &Path) -> Result<String, String> {
    let mut out = String::from(
        "\n## Worked pages\n\nCompiled files: pages of `crates/components/examples`, then an application's manifest, the script that mounts it and its module's types.\n",
    );
    for path in PAGES {
        let text = std::fs::read_to_string(root.join(path)).map_err(|e| format!("{path}: {e}"))?;
        let language = match Path::new(path).extension().and_then(|e| e.to_str()) {
            Some("ts") => "ts",
            Some("toml") => "toml",
            _ => "rust",
        };
        let _ = write!(
            out,
            "\n### {path}\n\n```{language}\n{}```\n",
            text.trim_start()
        );
    }
    out.push_str(ORDER);
    Ok(out)
}

/// How the whole catalogue prints a crate.
#[derive(Clone, Copy, PartialEq)]
enum Print {
    /// Every item with its signature, its refusal and its worked call: a page is written with these crates.
    Signatures,
    /// The same, and the law that each part's test states.
    Laws,
    /// The names alone: a subject of its own, which a page reads about when it uses it.
    Names,
}

/// The crates an application builds on. The derive crates are read only for what `viewtree`, `clocked` and `tileshost` re-export.
const LISTED: &[(&str, Print)] = &[
    ("clocked", Print::Names),
    ("components", Print::Signatures),
    ("prosopon", Print::Signatures),
    ("prosopon-store", Print::Signatures),
    ("scene", Print::Names),
    ("circuits", Print::Names),
    ("simulator", Print::Names),
    ("sourcefield", Print::Names),
    ("tiles", Print::Names),
    ("tileshost", Print::Names),
    ("typeset", Print::Names),
    ("viewtree", Print::Signatures),
];
const SUPPORT: &[&str] = &["clocked-derive", "tiles-derive", "viewtree-derive"];

/// Modules and items, by crate and path, and methods, by crate, type and name, that a host, a painter, a test or a part's own circuit uses and a page never names. The catalogue goes to the
/// author of a page, so they are left out; their items stay public.
const HOST_SIDE: &[(&str, &str)] = &[
    ("components", "action_sheet::MOST"),
    ("components", "action_sheet::TooMany"),
    ("components", "bottom"),
    ("components", "catalogue"),
    ("components", "code::TooLong"),
    ("components", "disclosure::Press"),
    ("components", "field::Kind"),
    ("components", "Inset::clamped"),
    ("components", "Inset::get"),
    ("components", "layers::Event"),
    ("components", "layers::Focus"),
    ("components", "layers::Key"),
    ("components", "layers::Layer"),
    ("components", "layers::Layers"),
    ("components", "layers::Told"),
    ("components", "lists::Pile"),
    ("components", "look"),
    ("components", "motion"),
    ("components", "Offers::answer"),
    ("components", "Offers::without"),
    ("components", "settle"),
    ("components", "sheet::Ev"),
    ("components", "sheet::Out"),
    ("components", "sheet::Seat"),
    ("components", "stack::Heard"),
    ("components", "stack::Next"),
    ("components", "stack::Reading"),
    ("components", "stylesheet"),
    ("components", "talk::Filling"),
    ("prosopon", "verdict"),
    ("prosopon-store", "server::opening_named"),
    // What a painter and a test read of a view.
    ("viewtree", "node::Place"),
    ("viewtree", "node::Step"),
    ("viewtree", "Attr::name"),
    ("viewtree", "Handler::call"),
    ("viewtree", "Lazy::draw"),
    ("viewtree", "Listener::answer"),
    ("viewtree", "Listener::on"),
    ("viewtree", "Node::answers"),
    ("viewtree", "Node::elements"),
    ("viewtree", "On::ALL"),
    ("viewtree", "On::code"),
    ("viewtree", "On::dom"),
    ("viewtree", "On::of"),
    ("viewtree", "Tag::ALL"),
    ("viewtree", "Tag::code"),
    ("viewtree", "Tag::name"),
    ("viewtree", "Tag::of"),
    // The words in which an event of a page reaches its handler.
    ("viewtree", "Finger::print"),
    ("viewtree", "Finger::read"),
    ("viewtree", "Key::print"),
    ("viewtree", "Key::read"),
    ("viewtree", "Picked::print"),
    ("viewtree", "Picked::read"),
    ("viewtree", "Slid::print"),
    ("viewtree", "Slid::read"),
    ("viewtree", "Struck::print"),
    ("viewtree", "Struck::read"),
    ("viewtree", "answer"),
    ("viewtree", "application"),
    ("viewtree", "asks"),
    ("viewtree", "dom"),
    ("viewtree", "host"),
    ("viewtree", "circuit"),
    ("viewtree", "paint"),
    ("viewtree", "part"),
    ("viewtree", "patch"),
    ("viewtree", "presses"),
    ("viewtree", "program"),
    ("viewtree", "still"),
    ("viewtree", "subpatch"),
    ("viewtree", "subs"),
    ("viewtree", "verdict"),
    ("viewtree", "wire"),
];

struct Line {
    /// The item's name, on the line of the item itself and not of its members.
    name: Option<String>,
    signature: String,
    doc: Option<String>,
    /// What the item's test in `components::laws` states.
    law: Option<String>,
    /// What the page that its diagnostic refuses does wrong.
    refuses: Option<String>,
    /// Its first doctest, on one line.
    example: Option<String>,
}

impl Line {
    fn new(signature: String, doc: Option<String>) -> Self {
        Self {
            name: None,
            signature,
            doc,
            law: None,
            refuses: None,
            example: None,
        }
    }
}

/// A crate and a module path inside it (empty for the root), in the order the catalogue lists them.
type Place = (usize, String);

struct Book<'a> {
    tree: &'a Tree,
    /// A type's inherent impls, as the module and index of each `impl` item.
    impls: HashMap<(usize, usize), Vec<(usize, usize)>>,
    emitted: HashSet<(usize, usize)>,
    sections: BTreeMap<Place, Vec<Line>>,
    evidence: RefCell<Evidence>,
}

/// The whole catalogue, or one listed crate with every signature when `only` names it. The limits are the whole one's.
pub fn render(root: &Path, only: Option<&str>) -> Result<String, String> {
    let listed: Vec<&str> = LISTED.iter().map(|(name, _)| *name).collect();
    if let Some(name) = only.filter(|n| !listed.contains(n)) {
        return Err(format!(
            "`{name}` is not a crate of the catalogue; those are {}",
            listed.join(", ")
        ));
    }
    let tree = Tree::load(root, &listed, SUPPORT)?;
    let mut book = Book {
        impls: inherent_impls(&tree)?,
        tree: &tree,
        emitted: HashSet::new(),
        sections: BTreeMap::new(),
        evidence: RefCell::new(Evidence::load(root, &tree)?),
    };
    for (krate, c) in tree.crates.iter().enumerate().filter(|(_, c)| c.listed) {
        book.walk(c.root, krate, &mut Vec::new())?;
        book.macros(krate)?;
    }
    book.evidence.borrow().finish()?;
    if let Some(name) = only {
        return Ok(book.one(name));
    }
    let (text, components) = book.text(&worked_pages(root)?);
    if components > COMPONENTS_LIMIT {
        return Err(format!(
            "the components part of the catalogue would be {components} bytes and its limit is {COMPONENTS_LIMIT}: shorten its lines or the worked pages."
        ));
    }
    if text.len() > LIMIT {
        return Err(format!(
            "the catalogue would be {} bytes and the limit is {LIMIT}: it goes into a prompt. Leave out in crates/catalogue what the author of a page never names.",
            text.len()
        ));
    }
    eprintln!("the catalogue: {} bytes", text.len());
    for (krate, c) in tree.crates.iter().enumerate().filter(|(_, c)| c.listed) {
        let n: usize = book
            .sections
            .iter()
            .filter(|((k, _), _)| *k == krate)
            .map(|(_, lines)| lines.len())
            .sum();
        eprintln!("  {}: {n} items", c.name);
    }
    Ok(text)
}

impl Book<'_> {
    fn walk(&mut self, m: usize, krate: usize, path: &mut Vec<String>) -> Result<(), String> {
        let tree = self.tree;
        let here = || (krate, path.join("::"));
        for (i, item) in tree.mods[m].items.iter().enumerate() {
            let host_side = item_name(item).is_some_and(|name| self.host_side(krate, path, &name));
            if is_public(item) && !host_side {
                let at = here();
                self.emit(m, i, at)?;
            }
        }
        for u in tree.mods[m].uses.iter().filter(|u| u.public) {
            for target in tree.resolve(m, &u.path)? {
                match (&u.binding, target) {
                    (_, Target::Foreign) | (Binding::Glob, Target::Item(..)) => {}
                    (Binding::Name(name), Target::Item(tm, ti)) => {
                        if self.reexport_adds(tm, ti) {
                            let renamed =
                                item_name(&tree.mods[tm].items[ti]).is_some_and(|n| n != *name);
                            if renamed {
                                return Err(format!(
                                    "`{}` is re-exported under another name; catalogue does not write those",
                                    u.path.join("::")
                                ));
                            }
                            let at = here();
                            self.emit(tm, ti, at)?;
                        }
                    }
                    (Binding::Name(_), Target::Module(inner)) => {
                        if !tree.nameable(inner) {
                            return Err(format!(
                                "`{}` re-exports a module nobody can name otherwise",
                                u.path.join("::")
                            ));
                        }
                    }
                    (Binding::Glob, Target::Module(inner)) => {
                        for i in 0..tree.mods[inner].items.len() {
                            if is_public(&tree.mods[inner].items[i]) && self.reexport_adds(inner, i)
                            {
                                let at = here();
                                self.emit(inner, i, at)?;
                            }
                        }
                    }
                }
            }
        }
        for &kid in &tree.mods[m].kids {
            if tree.mods[kid].public && !self.host_side(krate, path, &tree.mods[kid].name) {
                path.push(tree.mods[kid].name.clone());
                self.walk(kid, krate, path)?;
                path.pop();
            }
        }
        Ok(())
    }

    /// A user names an exported macro at the root of its crate, whichever module it is written in.
    fn macros(&mut self, krate: usize) -> Result<(), String> {
        let tree = self.tree;
        for (m, module) in tree.mods.iter().enumerate() {
            for (i, item) in module.items.iter().enumerate() {
                if module.krate == krate && is_macro_export(item) {
                    self.emit(m, i, (krate, String::new()))?;
                }
            }
        }
        Ok(())
    }

    fn host_side(&self, krate: usize, path: &[String], name: &str) -> bool {
        let whole = [path, &[name.to_owned()]].concat().join("::");
        HOST_SIDE.contains(&(self.tree.crates[krate].name.as_str(), whole.as_str()))
    }

    /// A `pub use` writes an item the catalogue would not otherwise reach: one defined where a user cannot name it.
    fn reexport_adds(&self, m: usize, i: usize) -> bool {
        let item = &self.tree.mods[m].items[i];
        (!self.tree.nameable(m) || !is_public(item)) && !self.emitted.contains(&(m, i))
    }

    fn emit(&mut self, m: usize, i: usize, at: Place) -> Result<(), String> {
        if self.emitted.insert((m, i)) {
            let lines = self.lines(m, i)?;
            self.sections.entry(at).or_default().extend(lines);
        }
        Ok(())
    }

    fn lines(&self, m: usize, i: usize) -> Result<Vec<Line>, String> {
        let item = &self.tree.mods[m].items[i];
        let mut lines = Vec::new();
        let doc = doc(attrs(item));
        match item {
            Item::Fn(f) => {
                let signature = match macro_kind(&f.attrs) {
                    Some(kind) => kind,
                    None => shorten(&fn_text(f)),
                };
                lines.push(Line::new(signature, doc));
            }
            Item::Struct(s) => {
                let mut s = s.clone();
                s.attrs.clear();
                s.vis = Visibility::Inherited;
                elide_private(&mut s.fields);
                lines.push(Line::new(shorten(&print(Item::Struct(s))), doc));
            }
            Item::Enum(e) => lines.push(Line::new(enum_signature(e), doc)),
            Item::Trait(t) => lines.extend(trait_lines(t, doc)),
            Item::Type(t) => {
                let mut t = t.clone();
                t.attrs.clear();
                t.vis = Visibility::Inherited;
                lines.push(Line::new(shorten(&print(Item::Type(t))), doc));
            }
            Item::Const(c) => {
                let mut c = c.clone();
                c.attrs.clear();
                c.vis = Visibility::Inherited;
                c.expr = Box::new(parse_quote!(_));
                lines.push(Line::new(without_value(&print(Item::Const(c))), doc));
            }
            Item::Static(s) => {
                let mut s = s.clone();
                s.attrs.clear();
                s.vis = Visibility::Inherited;
                s.expr = Box::new(parse_quote!(_));
                lines.push(Line::new(without_value(&print(Item::Static(s))), doc));
            }
            Item::Macro(_) => {
                let name = item_name(item).ok_or("a macro without a name")?;
                lines.push(Line::new(format!("macro {name}!"), doc));
            }
            other => {
                return Err(format!(
                    "catalogue does not write this kind of item: {}",
                    print(other.clone())
                ));
            }
        }
        if matches!(item, Item::Struct(_) | Item::Enum(_)) {
            let owner = item_name(item).ok_or("a type without a name")?;
            for &(im, ii) in self.impls.get(&(m, i)).into_iter().flatten() {
                let Item::Impl(imp) = &self.tree.mods[im].items[ii] else {
                    continue;
                };
                for member in &imp.items {
                    let Some((member, doc)) = public_member(member) else {
                        continue;
                    };
                    if let TraitItem::Fn(f) = &member
                        && self.host_side(
                            self.tree.mods[m].krate,
                            &[],
                            &format!("{owner}::{}", f.sig.ident),
                        )
                    {
                        continue;
                    }
                    let line = Line::new(shorten(&member_text(&owner, member)), doc);
                    let joined = lines.last().and_then(|before| before.and(&line, &owner));
                    match (joined, lines.last_mut()) {
                        (Some(both), Some(before)) => before.signature = both,
                        _ => lines.push(line),
                    }
                }
            }
        }
        if let Some(head) = lines.first_mut() {
            head.name = item_name(item);
        }
        self.add_evidence(m, item, &mut lines)?;
        Ok(lines)
    }

    /// The law, the refusal and the worked call of an item go on its own line, the first.
    fn add_evidence(&self, m: usize, item: &Item, lines: &mut [Line]) -> Result<(), String> {
        let name = item_name(item);
        let mut evidence = self.evidence.borrow_mut();
        let Some(head) = lines.first_mut() else {
            return Ok(());
        };
        let ours = self.tree.crates[self.tree.mods[m].krate].name == SURFACE_CRATE;
        head.law = name
            .as_deref()
            .filter(|_| ours)
            .and_then(|n| evidence.law(n));
        head.example = example(item);
        if let Item::Trait(t) = item {
            head.refuses = evidence.refuses(&t.attrs)?;
        }
        let surface = ours && matches!(item, Item::Fn(f) if is_surface(f));
        if surface {
            let name = name.unwrap_or_default();
            if head.law.is_none() {
                return Err(format!(
                    "`{name}` has no law: name it with `#[doc(alias = \"{name}\")]` on the test of its law in `components::laws`"
                ));
            }
            if head.example.is_none() {
                return Err(format!("`{name}` has no worked call: give it a doctest"));
            }
        }
        Ok(())
    }

    /// The catalogue, and the bytes that belong to the components part: its section, the pages and the order.
    fn text(&self, pages: &str) -> (String, usize) {
        let mut out = String::from(
            "# Catalogue\n\n\
             The public items of this library, one line each: the signature, then the first line of its doc. A method or an\n\
             associated item is written `fn Type::name`. Bounds are shortened, private fields are `..`,\n\
             and an example leaves out what it uses of `components` and `std`.\n\
             A crate that a page is not written with is listed by the names of its items: `cargo run -p catalogue -- <crate>`\n\
             prints any crate with its signatures, and with the law that the test of each part states.\n\
             Generated by `cargo run -p catalogue`; do not edit.\n",
        );
        let mut components = pages.len();
        for (krate, (name, print)) in LISTED.iter().enumerate() {
            let before = out.len();
            self.section(&mut out, krate, *print);
            if *name == SURFACE_CRATE {
                components += out.len() - before;
            }
        }
        out.push_str(pages);
        (out, components)
    }

    fn one(&self, name: &str) -> String {
        let mut out = String::new();
        for (krate, _) in LISTED.iter().enumerate().filter(|(_, (n, _))| *n == name) {
            self.section(&mut out, krate, Print::Laws);
        }
        out
    }

    /// A crate's heading and its modules. `Tree::load` numbers the listed crates in the order of `LISTED`.
    fn section(&self, out: &mut String, krate: usize, print: Print) {
        let c = &self.tree.crates[krate];
        let _ = write!(out, "\n## {}\n\n{}\n", c.name, c.description);
        let modules = self
            .sections
            .range((krate, String::new())..(krate + 1, String::new()));
        for ((_, path), lines) in modules {
            let module = if path.is_empty() {
                c.name.replace('-', "_")
            } else {
                format!("{}::{path}", c.name.replace('-', "_"))
            };
            match print {
                Print::Names => {
                    let mut names: Vec<&str> =
                        lines.iter().filter_map(|l| l.name.as_deref()).collect();
                    let mut seen = HashSet::new();
                    names.retain(|n| seen.insert(*n));
                    let _ = writeln!(out, "- {module}: {}", names.join(", "));
                }
                Print::Signatures | Print::Laws => {
                    if path.is_empty() {
                        out.push('\n');
                    } else {
                        let _ = writeln!(out, "\n### {module}");
                    }
                    for line in lines {
                        line.write(out, print);
                    }
                }
            }
        }
    }
}

impl Line {
    /// The signature of two constants of `owner` in one, when they have one type and no doc.
    fn and(&self, next: &Line, owner: &str) -> Option<String> {
        let of = |line: &Line| {
            let bare = line.doc.is_none().then_some(&line.signature)?;
            let (names, ty) = bare.strip_prefix("const ")?.split_once(": ")?;
            let names = names.strip_prefix(owner)?.strip_prefix("::")?;
            Some((names.to_string(), ty.to_string()))
        };
        let ((names, ty), (name, same)) = (of(self)?, of(next)?);
        (ty == same).then(|| format!("const {owner}::{names}, {name}: {ty}"))
    }

    fn write(&self, out: &mut String, print: Print) {
        out.push_str("- ");
        out.push_str(&self.signature);
        if let Some(doc) = &self.doc {
            out.push_str(" // ");
            out.push_str(doc);
        }
        out.push('\n');
        for (what, text) in [
            ("law", self.law.as_ref().filter(|_| print == Print::Laws)),
            ("refuses", self.refuses.as_ref()),
            ("example", self.example.as_ref()),
        ] {
            if let Some(text) = text {
                let _ = writeln!(out, "  - {what}: {text}");
            }
        }
    }
}

/// Where an item is: its module, then its place in the module.
type At = (usize, usize);

fn inherent_impls(tree: &Tree) -> Result<HashMap<At, Vec<At>>, String> {
    let mut found: HashMap<At, Vec<At>> = HashMap::new();
    for (m, module) in tree.mods.iter().enumerate() {
        for (i, item) in module.items.iter().enumerate() {
            let Item::Impl(imp) = item else { continue };
            let (None, Type::Path(p)) = (&imp.trait_, &*imp.self_ty) else {
                continue;
            };
            let path: Vec<String> = p
                .path
                .segments
                .iter()
                .map(|s| s.ident.to_string())
                .collect();
            for target in tree.resolve(m, &path)? {
                if let Target::Item(tm, ti) = target {
                    found.entry((tm, ti)).or_default().push((m, i));
                }
            }
        }
    }
    Ok(found)
}

fn is_public(item: &Item) -> bool {
    let vis = match item {
        Item::Fn(i) => &i.vis,
        Item::Struct(i) => &i.vis,
        Item::Enum(i) => &i.vis,
        Item::Union(i) => &i.vis,
        Item::Trait(i) => &i.vis,
        Item::TraitAlias(i) => &i.vis,
        Item::Type(i) => &i.vis,
        Item::Const(i) => &i.vis,
        Item::Static(i) => &i.vis,
        _ => return false,
    };
    matches!(vis, Visibility::Public(_))
}

fn is_macro_export(item: &Item) -> bool {
    matches!(item, Item::Macro(m) if m.ident.is_some() && m.attrs.iter().any(|a| a.path().is_ident("macro_export")))
}

/// How a procedural macro is written: a derive as `#[derive(Name)]`, the others by their kind.
fn macro_kind(attrs: &[Attribute]) -> Option<String> {
    if let Some(name) = derive_name(attrs) {
        return Some(format!("#[derive({name})]"));
    }
    None
}

/// The longest a doc line gets, in characters.
const DOC_WIDTH: usize = 60;

/// The doc line up to its first full stop, and no more than `DOC_WIDTH` characters, cut at a word.
pub fn first_sentence(line: &str, width: usize) -> String {
    let sentence = line
        .split_once(". ")
        .map_or(line, |(head, _)| head)
        .trim_end_matches('.');
    if sentence.chars().count() <= width {
        return sentence.to_string();
    }
    let cut: String = sentence.chars().take(width).collect();
    let words = cut.rsplit_once(' ').map_or(cut.as_str(), |(head, _)| head);
    format!("{}…", words.trim_end_matches([',', ';', ':']))
}

/// An enum on one line, with its variants' fields: a page constructs and matches them.
fn enum_signature(e: &syn::ItemEnum) -> String {
    let mut e = e.clone();
    e.attrs.clear();
    e.vis = Visibility::Inherited;
    for v in &mut e.variants {
        v.attrs.clear();
        v.fields.iter_mut().for_each(|f| f.attrs.clear());
    }
    shorten(&print(Item::Enum(e)))
}

/// A trait's own line, then a line for each member that has no body to write and is not `#[doc(hidden)]`.
fn trait_lines(t: &syn::ItemTrait, doc: Option<String>) -> Vec<Line> {
    let owner = t.ident.to_string();
    let mut head = t.clone();
    head.attrs.clear();
    head.vis = Visibility::Inherited;
    head.items.clear();
    let mut lines = vec![Line::new(shorten(&print(Item::Trait(head))), doc)];
    for member in &t.items {
        if let Some(member) = bodiless(member) {
            let doc = doc_of_member(&member, &t.items);
            lines.push(Line::new(shorten(&member_text(&owner, member)), doc));
        }
    }
    lines
}

/// A `const` or `static` as its signature, without the value, which the printer was given as `_`.
fn without_value(text: &str) -> String {
    text.trim_end_matches(" = _;").to_string()
}

/// The first sentence of an item's doc, and none where the doc starts with a heading, as `# Errors` does.
fn doc(attrs: &[Attribute]) -> Option<String> {
    let line = attrs.iter().find_map(|a| match &a.meta {
        syn::Meta::NameValue(nv) if nv.path.is_ident("doc") => match &nv.value {
            Expr::Lit(syn::ExprLit {
                lit: syn::Lit::Str(s),
                ..
            }) => {
                let line = s.value().trim().to_string();
                (!line.is_empty()).then_some(line)
            }
            _ => None,
        },
        _ => None,
    })?;
    (!line.starts_with("# ")).then(|| first_sentence(&line, DOC_WIDTH))
}

/// A signature without the `mut` of an argument that is taken whole: it is the body's business.
fn seen_by_caller(sig: &syn::Signature) -> syn::Signature {
    let mut sig = sig.clone();
    for input in &mut sig.inputs {
        match input {
            syn::FnArg::Receiver(r) if r.reference.is_none() => r.mutability = None,
            syn::FnArg::Receiver(_) => {}
            syn::FnArg::Typed(a) => {
                if let syn::Pat::Ident(name) = &mut *a.pat {
                    name.mutability = None;
                }
            }
        }
    }
    sig
}

fn fn_text(f: &syn::ItemFn) -> String {
    let bare = ItemFn {
        attrs: Vec::new(),
        vis: Visibility::Inherited,
        sig: seen_by_caller(&f.sig),
        block: Box::new(parse_quote!({})),
    };
    print(Item::Fn(bare)).trim_end_matches(" {}").to_string()
}

/// A member of a trait with its attributes and its default removed, as what the caller sees of it.
fn bodiless(member: &TraitItem) -> Option<TraitItem> {
    match member {
        TraitItem::Fn(f) if is_doc_hidden(&f.attrs) => None,
        TraitItem::Fn(f) => Some(TraitItem::Fn(TraitItemFn {
            attrs: Vec::new(),
            default: None,
            semi_token: Some(syn::token::Semi::default()),
            ..f.clone()
        })),
        TraitItem::Const(c) => Some(TraitItem::Const(TraitItemConst {
            attrs: Vec::new(),
            default: None,
            ..c.clone()
        })),
        TraitItem::Type(t) => Some(TraitItem::Type(syn::TraitItemType {
            attrs: Vec::new(),
            default: None,
            ..t.clone()
        })),
        _ => None,
    }
}

fn doc_of_member(member: &TraitItem, all: &[TraitItem]) -> Option<String> {
    let name = member_ident(member)?;
    all.iter()
        .find(|m| member_ident(m).as_deref() == Some(name.as_str()))
        .and_then(|m| match m {
            TraitItem::Fn(f) => doc(&f.attrs),
            TraitItem::Const(c) => doc(&c.attrs),
            TraitItem::Type(t) => doc(&t.attrs),
            _ => None,
        })
}

fn member_ident(member: &TraitItem) -> Option<String> {
    match member {
        TraitItem::Fn(f) => Some(f.sig.ident.to_string()),
        TraitItem::Const(c) => Some(c.ident.to_string()),
        TraitItem::Type(t) => Some(t.ident.to_string()),
        _ => None,
    }
}

/// A `pub` method or constant of an inherent impl, as a trait member, with its doc.
fn public_member(member: &ImplItem) -> Option<(TraitItem, Option<String>)> {
    match member {
        ImplItem::Fn(f) if is_doc_hidden(&f.attrs) => None,
        ImplItem::Const(c) if is_doc_hidden(&c.attrs) => None,
        ImplItem::Fn(f) if matches!(f.vis, Visibility::Public(_)) => Some((
            TraitItem::Fn(TraitItemFn {
                attrs: Vec::new(),
                sig: seen_by_caller(&f.sig),
                default: None,
                semi_token: Some(syn::token::Semi::default()),
            }),
            doc(&f.attrs),
        )),
        ImplItem::Const(c) if matches!(c.vis, Visibility::Public(_)) => Some((
            TraitItem::Const(TraitItemConst {
                attrs: Vec::new(),
                const_token: c.const_token,
                ident: c.ident.clone(),
                generics: c.generics.clone(),
                colon_token: c.colon_token,
                ty: c.ty.clone(),
                default: None,
                semi_token: c.semi_token,
            }),
            doc(&c.attrs),
        )),
        _ => None,
    }
}

/// `fn Owner::name(..)`: a member printed alone in a trait, with the owner put before its name.
fn member_text(owner: &str, member: TraitItem) -> String {
    let (keyword, name) = match &member {
        TraitItem::Fn(f) => ("fn", f.sig.ident.to_string()),
        TraitItem::Const(c) => ("const", c.ident.to_string()),
        TraitItem::Type(t) => ("type", t.ident.to_string()),
        _ => return String::new(),
    };
    let mut wrapper: ItemTrait = parse_quote!(
        trait T {}
    );
    wrapper.items.push(member);
    let text = print(Item::Trait(wrapper));
    let inner = text
        .trim_start_matches("trait T { ")
        .trim_end_matches(" }")
        .trim_end_matches(';')
        .to_string();
    inner.replacen(
        &format!("{keyword} {name}"),
        &format!("{keyword} {owner}::{name}"),
        1,
    )
}

/// Keeps the `pub` fields without the word, and writes `..` for the others.
fn elide_private(fields: &mut Fields) {
    let marker = |named: bool| Field {
        attrs: Vec::new(),
        vis: Visibility::Inherited,
        mutability: FieldMutability::None,
        ident: named.then(|| parse_quote!(__)),
        colon_token: named.then(Default::default),
        ty: parse_quote!(__elided),
    };
    let (named, list) = match fields {
        Fields::Named(f) => (true, &mut f.named),
        Fields::Unnamed(f) => (false, &mut f.unnamed),
        Fields::Unit => return,
    };
    let before = list.len();
    let kept: Vec<Field> = list
        .iter()
        .filter(|f| matches!(f.vis, Visibility::Public(_)))
        .cloned()
        .map(|mut f| {
            f.attrs.clear();
            f.vis = Visibility::Inherited;
            f
        })
        .collect();
    let elided = kept.len() < before;
    list.clear();
    list.extend(kept);
    if elided {
        list.push(marker(named));
    }
}

fn print(item: Item) -> String {
    let file = syn::File {
        shebang: None,
        attrs: Vec::new(),
        items: vec![item],
    };
    one_line(&prettyplease::unparse(&file))
        .replace("__: __elided", "..")
        .replace("__elided", "..")
}

/// The printer breaks long items over lines; the catalogue wants one.
fn one_line(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .replace("( ", "(")
        .replace(" )", ")")
        .replace(", )", ")")
        .replace(", }", " }")
        .replace(", >", ">")
}

/// Shortens a line: a signature's `where` clause is for the compiler; the reader has the bounds at the item.
fn shorten(text: &str) -> String {
    let head = text.trim_end_matches(';').trim_end_matches(" {}");
    let head = head.split_once(" where ").map_or(head, |(head, _)| head);
    head.replace(",)", ")")
}
