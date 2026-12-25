//! The modules of the crates, and what a path names in them.

use std::fs;
use std::path::Path;

use syn::{Attribute, Item, UseTree, Visibility};

/// What a `use` brings in: one name, or every public name of a module.
pub enum Binding {
    Name(String),
    Glob,
}

pub struct Use {
    pub public: bool,
    pub path: Vec<String>,
    pub binding: Binding,
}

pub struct Mod {
    pub name: String,
    pub parent: Option<usize>,
    pub krate: usize,
    /// A user can name this module: it is `pub`, not hidden, and not for tests.
    pub public: bool,
    /// Everything in the module but its modules and its `use`s, in source order.
    pub items: Vec<Item>,
    pub uses: Vec<Use>,
    pub kids: Vec<usize>,
}

pub struct Crate {
    pub name: String,
    pub description: String,
    pub root: usize,
    /// The crate is part of the catalogue; the others are read only to find what a listed crate re-exports.
    pub listed: bool,
}

/// What a path names. A name outside the workspace (`std`, a published crate) is `Foreign`, and so is a variant or an
/// associated item of an item.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Item(usize, usize),
    Module(usize),
    Foreign,
}

pub struct Tree {
    pub mods: Vec<Mod>,
    pub crates: Vec<Crate>,
}

const DEPTH: u32 = 16;

impl Tree {
    /// Reads `crates/<name>/src/lib.rs` and the modules it declares, for each crate named.
    pub fn load(root: &Path, listed: &[&str], support: &[&str]) -> Result<Tree, String> {
        let mut tree = Tree {
            mods: Vec::new(),
            crates: Vec::new(),
        };
        for (name, is_listed) in listed
            .iter()
            .map(|n| (n, true))
            .chain(support.iter().map(|n| (n, false)))
        {
            let dir = root.join("crates").join(name);
            let manifest =
                fs::read_to_string(dir.join("Cargo.toml")).map_err(|e| format!("{name}: {e}"))?;
            let description = manifest
                .lines()
                .find_map(|l| l.strip_prefix("description = \"")?.strip_suffix('"'))
                .unwrap_or_default()
                .to_string();
            let krate = tree.crates.len();
            let src = dir.join("src");
            let file = parse(&src.join("lib.rs"))?;
            tree.crates.push(Crate {
                name: (*name).to_string(),
                description,
                root: 0,
                listed: is_listed,
            });
            let root_mod = tree.add_mod(krate, None, name, true, file.items, &src)?;
            tree.crates[krate].root = root_mod;
        }
        Ok(tree)
    }

    fn add_mod(
        &mut self,
        krate: usize,
        parent: Option<usize>,
        name: &str,
        public: bool,
        items: Vec<Item>,
        dir: &Path,
    ) -> Result<usize, String> {
        let id = self.mods.len();
        self.mods.push(Mod {
            name: name.to_string(),
            parent,
            krate,
            public,
            items: Vec::new(),
            uses: Vec::new(),
            kids: Vec::new(),
        });
        for item in items {
            match item {
                Item::Mod(m) if !is_test(&m.attrs) => {
                    let public = matches!(m.vis, Visibility::Public(_))
                        && !is_hidden(&m.attrs, &m.ident.to_string());
                    let kid_dir = dir.join(m.ident.to_string());
                    let (content, kid_dir) = if let Some((_, content)) = m.content {
                        (content, kid_dir)
                    } else {
                        let flat = dir.join(format!("{}.rs", m.ident));
                        let nested = kid_dir.join("mod.rs");
                        let path = if flat.exists() { flat } else { nested };
                        (parse(&path)?.items, kid_dir)
                    };
                    let kid = self.add_mod(
                        krate,
                        Some(id),
                        &m.ident.to_string(),
                        public,
                        content,
                        &kid_dir,
                    )?;
                    self.mods[id].kids.push(kid);
                }
                Item::Use(u) if !is_test(&u.attrs) => {
                    let public = matches!(u.vis, Visibility::Public(_));
                    let mut found = Vec::new();
                    flatten(&u.tree, &mut Vec::new(), &mut found);
                    self.mods[id]
                        .uses
                        .extend(found.into_iter().map(|(path, binding)| Use {
                            public,
                            path,
                            binding,
                        }));
                }
                item if !is_test(attrs(&item))
                    && !is_doc_hidden(attrs(&item))
                    && !matches!(item, Item::Mod(_) | Item::Use(_)) =>
                {
                    self.mods[id].items.push(item);
                }
                _ => {}
            }
        }
        Ok(id)
    }

    /// The listed crate's root and every module between it and `m` are public.
    pub fn nameable(&self, m: usize) -> bool {
        let module = &self.mods[m];
        self.crates[module.krate].listed
            && module.public
            && module.parent.is_none_or(|p| self.nameable(p))
    }

    pub fn resolve(&self, at: usize, path: &[String]) -> Result<Vec<Target>, String> {
        self.resolve_in(at, path, 0)
    }

    fn resolve_in(&self, at: usize, path: &[String], depth: u32) -> Result<Vec<Target>, String> {
        if depth > DEPTH {
            return Err(format!(
                "`{}` in `{}` loops",
                path.join("::"),
                self.mods[at].name
            ));
        }
        let Some((first, rest)) = path.split_first() else {
            return Ok(vec![Target::Module(at)]);
        };
        let mut current = match first.as_str() {
            "crate" => vec![Target::Module(self.crates[self.mods[at].krate].root)],
            "self" => vec![Target::Module(at)],
            "super" => self.up(at)?,
            name => {
                let local = self.lookup(at, name, !rest.is_empty(), depth)?;
                if !local.is_empty() {
                    local
                } else if let Some(c) = self
                    .crates
                    .iter()
                    .find(|c| c.name.replace('-', "_") == name)
                {
                    vec![Target::Module(c.root)]
                } else {
                    vec![Target::Foreign]
                }
            }
        };
        for (i, seg) in rest.iter().enumerate() {
            let inner = i + 1 < rest.len();
            let mut next = Vec::new();
            for target in &current {
                match target {
                    Target::Module(m) if seg == "super" => next.extend(self.up(*m)?),
                    Target::Module(m) if seg == "self" => next.push(Target::Module(*m)),
                    Target::Module(m) => next.extend(self.lookup(*m, seg, inner, depth)?),
                    Target::Item(..) | Target::Foreign => next.push(Target::Foreign),
                }
            }
            if next.is_empty() {
                return Err(format!(
                    "cannot resolve `{}` from module `{}`",
                    path.join("::"),
                    self.mods[at].name
                ));
            }
            current = next;
        }
        Ok(current)
    }

    fn up(&self, m: usize) -> Result<Vec<Target>, String> {
        let parent = self.mods[m]
            .parent
            .ok_or_else(|| format!("`super` above the root of `{}`", self.mods[m].name))?;
        Ok(vec![Target::Module(parent)])
    }

    /// What `name` is in module `m` (with `modules_only`, a name that a longer path goes through): its own items and modules and what its named `use`s bring in; only when there is none, what
    /// its glob `use`s bring in, as in Rust, where a glob never shadows a name written out.
    fn lookup(
        &self,
        m: usize,
        name: &str,
        modules_only: bool,
        depth: u32,
    ) -> Result<Vec<Target>, String> {
        let module = &self.mods[m];
        let mut found: Vec<Target> = module
            .items
            .iter()
            .enumerate()
            .filter(|(_, item)| item_name(item).as_deref() == Some(name))
            .map(|(i, _)| Target::Item(m, i))
            .collect();
        found.extend(
            module
                .kids
                .iter()
                .filter(|k| self.mods[**k].name == name)
                .map(|k| Target::Module(*k)),
        );
        if modules_only && found.iter().any(|t| matches!(t, Target::Module(_))) {
            // A path that goes on past this name needs a module, and a module written here is the one meant;
            // a `use` of the same name (`pub use answered::answered;`) brings in the function beside it.
            found.retain(|t| matches!(t, Target::Module(_)));
            return Ok(found);
        }
        for u in &module.uses {
            if matches!(&u.binding, Binding::Name(n) if n == name) {
                found.extend(self.resolve_in(m, &u.path, depth + 1)?);
            }
        }
        if found.is_empty() {
            for u in module
                .uses
                .iter()
                .filter(|u| matches!(u.binding, Binding::Glob))
            {
                for target in self.resolve_in(m, &u.path, depth + 1)? {
                    if let Target::Module(inner) = target {
                        found.extend(self.lookup(inner, name, modules_only, depth + 1)?);
                    }
                }
            }
        }
        Ok(found)
    }
}

fn parse(path: &Path) -> Result<syn::File, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    syn::parse_file(&text).map_err(|e| format!("{}: {e}", path.display()))
}

fn flatten(tree: &UseTree, prefix: &mut Vec<String>, into: &mut Vec<(Vec<String>, Binding)>) {
    match tree {
        UseTree::Path(p) => {
            prefix.push(p.ident.to_string());
            flatten(&p.tree, prefix, into);
            prefix.pop();
        }
        UseTree::Name(n) if n.ident == "self" => {
            if let Some(last) = prefix.last() {
                into.push((prefix.clone(), Binding::Name(last.clone())));
            }
        }
        UseTree::Name(n) => {
            let mut path = prefix.clone();
            path.push(n.ident.to_string());
            into.push((path, Binding::Name(n.ident.to_string())));
        }
        UseTree::Rename(r) if r.rename == "_" => {}
        UseTree::Rename(r) => {
            let mut path = prefix.clone();
            path.push(r.ident.to_string());
            into.push((path, Binding::Name(r.rename.to_string())));
        }
        UseTree::Glob(_) => into.push((prefix.clone(), Binding::Glob)),
        UseTree::Group(g) => g.items.iter().for_each(|t| flatten(t, prefix, into)),
    }
}

/// The names a user writes for an item: its own, or for a derive macro the name the derive is used by.
pub fn item_name(item: &Item) -> Option<String> {
    match item {
        Item::Fn(f) => Some(derive_name(&f.attrs).unwrap_or_else(|| f.sig.ident.to_string())),
        Item::Struct(i) => Some(i.ident.to_string()),
        Item::Enum(i) => Some(i.ident.to_string()),
        Item::Union(i) => Some(i.ident.to_string()),
        Item::Trait(i) => Some(i.ident.to_string()),
        Item::TraitAlias(i) => Some(i.ident.to_string()),
        Item::Type(i) => Some(i.ident.to_string()),
        Item::Const(i) => Some(i.ident.to_string()),
        Item::Static(i) => Some(i.ident.to_string()),
        Item::Macro(i) => i.ident.as_ref().map(ToString::to_string),
        _ => None,
    }
}

pub fn derive_name(attrs: &[Attribute]) -> Option<String> {
    let attr = attrs
        .iter()
        .find(|a| a.path().is_ident("proc_macro_derive"))?;
    let first = attr
        .meta
        .require_list()
        .ok()?
        .tokens
        .clone()
        .into_iter()
        .next()?;
    Some(first.to_string())
}

pub fn attrs(item: &Item) -> &[Attribute] {
    match item {
        Item::Const(i) => &i.attrs,
        Item::Enum(i) => &i.attrs,
        Item::ExternCrate(i) => &i.attrs,
        Item::Fn(i) => &i.attrs,
        Item::ForeignMod(i) => &i.attrs,
        Item::Impl(i) => &i.attrs,
        Item::Macro(i) => &i.attrs,
        Item::Mod(i) => &i.attrs,
        Item::Static(i) => &i.attrs,
        Item::Struct(i) => &i.attrs,
        Item::Trait(i) => &i.attrs,
        Item::TraitAlias(i) => &i.attrs,
        Item::Type(i) => &i.attrs,
        Item::Union(i) => &i.attrs,
        Item::Use(i) => &i.attrs,
        _ => &[],
    }
}

pub fn is_test(attrs: &[Attribute]) -> bool {
    attrs.iter().any(|a| {
        a.path().is_ident("cfg") && a.parse_args::<syn::Ident>().is_ok_and(|i| i == "test")
    })
}

fn is_doc_hidden(attrs: &[Attribute]) -> bool {
    attrs.iter().any(|a| {
        a.path().is_ident("doc") && a.parse_args::<syn::Ident>().is_ok_and(|i| i == "hidden")
    })
}

/// Modules a user would not call into: the law kit a test runs, the TypeScript the contract tests write, and the pieces
/// in every state that the gallery draws.
const SUPPORT_MODULES: &[&str] = &["laws", "contract", "catalogue"];

fn is_hidden(attrs: &[Attribute], name: &str) -> bool {
    is_doc_hidden(attrs) || SUPPORT_MODULES.contains(&name)
}
