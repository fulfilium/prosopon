//! What the page shows, read once from the page's fragment: `#<route>[?<store>[&<store>...][&+<genesis>/<id>]]`,
//! where the route is `/` for the list or `/todo/[<part>/]<id>` for a todo's page, and a store is
//! `[label=]where[!genesis]` with `where` as `gh:owner/repo[@ref][/dir...]` or a base URL. The part that starts
//! with `+` is the objective, the group the list is priced under: no store's text starts with `+` (a label is
//! `a-z`, `0-9`, `_` and `-`, a place starts with `gh:` or `http`), so it cannot be read as a store, and a store
//! may be labelled `objective`. A fragment that names no store, an empty one
//! or `#/` or `#/todo/<id>` or any of these with a bare `?`, means the one store at the page's own base URL: the
//! directory the page is served from, which the host gives with the fragment. A value of [`Address`] is one that can be
//! fetched, a value of [`Stores`] is one to eight of them whose labels are told apart, and a value of
//! [`Fragment`] names a route and such stores, so nothing after the parse checks any of them again.
//!
//! Five laws hold, and `tests/address.rs` checks them:
//!
//! - what [`Address::read`] reads, [`Display`](fmt::Display) prints back to the same value, and so does
//!   what [`Fragment::read`] reads, whether its route is the list or a todo, however many stores it names, and
//!   whether it names an objective;
//! - the URLs of a `gh:` address have the owner and repository the address names, whatever `.` and `..`
//!   its text holds, because a `.` or `..` part of a ref or a directory is refused;
//! - a base URL is https, or it is plain http and either on this machine's loopback or on the origin the page
//!   itself was served from over plain http ([`Served`]), and no other. A page served over https reads no plain
//!   http store, and the origin that a page came from over http is one the page could already reach.

use std::collections::BTreeSet;
use std::fmt;

use prodrome::event::{Hash, TodoId};
use prosopon::component;
use url::{Host, Origin, Url};

/// The most text one store takes in the fragment, escapes included.
const LONGEST_STORE: usize = 1024;

/// The most stores one link names.
pub const MOST_STORES: usize = 8;

/// The longest label of a part: a store's label of 32 characters, `-`, and a genesis of 64.
const LONGEST_PART: usize = 32 + 1 + 64;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Refused {
    #[error("a link names at most {MOST_STORES} stores, and this one names {0}")]
    TooMany(usize),
    #[error("two stores of the link are both labelled {0:?}")]
    Twice(String),
    #[error("a store's text is at most {LONGEST_STORE} characters")]
    TooLong,
    #[error("{0:?} has a broken % escape")]
    Escape(String),
    #[error("{0:?} is not a label (a-z, 0-9, _ and -, at most 32)")]
    Label(String),
    #[error("the text after ! is a genesis: 64 lowercase hex")]
    Genesis,
    #[error(
        "a store is gh:owner/repository or a base URL that starts with https:// (or http://, where allowed)"
    )]
    Where,
    #[error("{0:?} is not a GitHub owner")]
    Owner(String),
    #[error("gh: needs owner/repository")]
    Repository,
    #[error("{0:?} is not a repository name")]
    Repo(String),
    #[error("the ref {0:?} has an empty part, or a part . or ..")]
    Ref(String),
    #[error("the directory segment {0:?} is not allowed")]
    Segment(String),
    #[error("{0:?} is not a URL")]
    Url(String),
    #[error("a base URL holds no query and no fragment")]
    Query,
    #[error(
        "a base URL is https (plain http only on this machine, or on the host the page came from over http)"
    )]
    Scheme,
    #[error("a base URL holds no user or password")]
    Credentials,
    #[error("the page is `#/` for the list or `#/todo/<id>` for a todo, and {0:?} is neither")]
    Route(String),
    #[error(
        "this page shows {shown} and the address now names {asked}: open that link as a page of its own"
    )]
    Reopen { shown: String, asked: String },
    #[error("{0:?} is not a todo's id (a-z, 0-9, _ and -)")]
    Todo(String),
    #[error("{0:?} is not one objective: + and a genesis (64 lowercase hex), /, and a todo's id")]
    Objective(String),
    #[error("{0:?} is not the label of a part of the list (a-z, 0-9, _ and -)")]
    Part(String),
}

/// The characters a component prints as they are; every other byte prints as `%XX`. The set leaves out
/// the characters the grammar reserves: `% & = ! ? # @ /` and space.
fn plain(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || b"-._~:$'()*+,;".contains(&byte)
}

fn escape(text: &str) -> String {
    text.bytes()
        .map(|byte| {
            if plain(byte) {
                char::from(byte).to_string()
            } else {
                format!("%{byte:02X}")
            }
        })
        .collect()
}

fn unescape(text: &str) -> Result<String, Refused> {
    let broken = || Refused::Escape(text.to_owned());
    let mut bytes = Vec::with_capacity(text.len());
    let mut rest = text.bytes();
    while let Some(byte) = rest.next() {
        if byte == b'%' {
            let hex = |b: Option<u8>| b.and_then(|b| char::from(b).to_digit(16));
            let (high, low) = (hex(rest.next()), hex(rest.next()));
            let both = high.zip(low).ok_or_else(broken)?;
            bytes.push(u8::try_from(both.0 * 16 + both.1).map_err(|_| broken())?);
        } else {
            bytes.push(byte);
        }
    }
    String::from_utf8(bytes).map_err(|_| broken())
}

/// A short name for a store, chosen by the link's author or derived from its place: 1 to 32 characters of
/// `a-z`, `0-9`, `_` and `-`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Name(String);

impl Name {
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn new(text: &str) -> Result<Self, Refused> {
        let fits = (1..=32).contains(&text.len())
            && text
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-');
        if fits {
            Ok(Name(text.to_owned()))
        } else {
            Err(Refused::Label(text.to_owned()))
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Label {
    /// The page derives one.
    Derived,
    Named(Name),
}

/// What a link expects of the store: anything, or that it holds one genesis.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pin {
    Any,
    Genesis(Hash),
}

/// A ref's name, whose `/` separates the parts of a name such as `feature/x`. No part is empty, `.` or `..`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ref(String);

impl Ref {
    pub fn new(name: String) -> Result<Self, Refused> {
        if name.split('/').any(|part| matches!(part, "" | "." | "..")) {
            Err(Refused::Ref(name))
        } else {
            Ok(Ref(name))
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Rev {
    /// The host's default branch.
    Default,
    Named(Ref),
}

/// A store in a repository on GitHub, in the directory `dir` of `rev`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Github {
    owner: String,
    repo: String,
    rev: Rev,
    dir: Vec<String>,
}

impl Github {
    pub fn new(owner: String, repo: String, rev: Rev, dir: Vec<String>) -> Result<Self, Refused> {
        let owner_fits = owner.len() <= 39
            && owner.starts_with(|c: char| c.is_ascii_alphanumeric())
            && owner
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-');
        if !owner_fits {
            return Err(Refused::Owner(owner));
        }
        let repo_fits = (1..=100).contains(&repo.len())
            && !matches!(repo.as_str(), "." | "..")
            && repo
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b".-_".contains(&b));
        if !repo_fits {
            return Err(Refused::Repo(repo));
        }
        if let Some(segment) = dir
            .iter()
            .find(|s| matches!(s.as_str(), "" | "." | "..") || s.contains('/'))
        {
            return Err(Refused::Segment(segment.clone()));
        }
        Ok(Github {
            owner,
            repo,
            rev,
            dir,
        })
    }

    /// `owner/repo[@ref][/dir...]`, as the fragment spells it.
    fn read(text: &str) -> Result<Self, Refused> {
        let (owner, rest) = text.split_once('/').ok_or(Refused::Repository)?;
        let (repo_text, dir) = rest
            .split_once('/')
            .map_or((rest, None), |(repo, dir)| (repo, Some(dir)));
        let (repo, rev) = match repo_text.split_once('@') {
            None => (repo_text, Rev::Default),
            Some((repo, rev)) => (repo, Rev::Named(Ref::new(unescape(rev)?)?)),
        };
        let dir = dir
            .into_iter()
            .flat_map(|dir| dir.split('/'))
            .map(unescape)
            .collect::<Result<_, _>>()?;
        Github::new(unescape(owner)?, unescape(repo)?, rev, dir)
    }

    /// The URL under which the store's `objects/` lies, with its `/`. `raw.githubusercontent.com` reads a
    /// ref's `/` as part of the ref.
    fn base(&self) -> String {
        let rev = match &self.rev {
            Rev::Default => vec!["HEAD"],
            Rev::Named(Ref(name)) => name.split('/').collect(),
        };
        let path: Vec<String> = [self.owner.as_str(), self.repo.as_str()]
            .into_iter()
            .chain(rev)
            .chain(self.dir.iter().map(String::as_str))
            .map(component)
            .collect();
        format!("https://raw.githubusercontent.com/{}/", path.join("/"))
    }

    /// GitHub's listing of the ref's files.
    ///
    /// It names the objects of a store with no `index.json`.
    #[must_use]
    pub fn tree_url(&self) -> String {
        let rev = match &self.rev {
            Rev::Default => "HEAD".to_owned(),
            Rev::Named(Ref(name)) => component(name),
        };
        format!(
            "https://api.github.com/repos/{}/{}/git/trees/{rev}?recursive=1",
            component(&self.owner),
            component(&self.repo)
        )
    }

    /// The path of `objects/` in that listing.
    ///
    /// It ends with its `/`.
    #[must_use]
    pub fn objects_path(&self) -> String {
        let dir = self.dir.iter().map(String::as_str);
        dir.chain(["objects", ""]).collect::<Vec<_>>().join("/")
    }
}

impl fmt::Display for Github {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "gh:{}/{}", escape(&self.owner), escape(&self.repo))?;
        if let Rev::Named(Ref(name)) = &self.rev {
            write!(f, "@{}", escape(name))?;
        }
        self.dir
            .iter()
            .try_for_each(|segment| write!(f, "/{}", escape(segment)))
    }
}

/// How the page itself was served, which fixes the plain http stores it may read besides those on this machine.
/// A page that came over plain http from an origin may read a store at that origin: the page reaches no host
/// by it that it had not reached already. A page served any other way, over https or from a file, reads no
/// plain http store off this machine, so a page that came over https never falls back to http for its own host.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Served {
    /// Over plain http, from this origin (scheme, host and port).
    Http(Origin),
    /// Any other way, or from a URL that does not parse.
    Otherwise,
}

impl Served {
    /// The way a page was served, from its base URL `site`, the directory it is served from.
    #[must_use]
    pub fn of(site: &str) -> Self {
        match Url::parse(site) {
            Ok(url) if url.scheme() == "http" => Served::Http(url.origin()),
            _ => Served::Otherwise,
        }
    }
}

/// A store on a static host, under a URL that ends with `/`: https, or http where no network is between the page
/// and the store: on this machine, or at the origin the page came from over http ([`Served`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Base(Url);

impl Base {
    pub fn read(text: &str, served: &Served) -> Result<Self, Refused> {
        if text.contains(['?', '#']) {
            return Err(Refused::Query);
        }
        let url = Url::parse(text).map_err(|_| Refused::Url(text.to_owned()))?;
        let here = match url.host() {
            Some(Host::Domain(name)) => name == "localhost",
            Some(Host::Ipv4(ip)) => ip.is_loopback(),
            Some(Host::Ipv6(ip)) => ip.is_loopback(),
            None => false,
        };
        let page_origin = matches!(served, Served::Http(origin) if *origin == url.origin());
        if !(url.scheme() == "https" || url.scheme() == "http" && (here || page_origin)) {
            return Err(Refused::Scheme);
        }
        if !url.username().is_empty() || url.password().is_some() {
            return Err(Refused::Credentials);
        }
        // Each segment in the one form that keeps it: decoded, then escaped, so two spellings of a path are one
        // address and no reserved character is raw in it.
        let segments = url
            .path_segments()
            .into_iter()
            .flatten()
            .map(|segment| unescape(segment).map(|decoded| escape(&decoded)))
            .collect::<Result<Vec<_>, _>>()?;
        let path = segments.join("/");
        let slash = if path.is_empty() || path.ends_with('/') {
            ""
        } else {
            "/"
        };
        let canonical = format!("{}/{path}{slash}", url.origin().ascii_serialization());
        Url::parse(&canonical)
            .map(Base)
            .map_err(|_| Refused::Url(canonical))
    }
}

impl fmt::Display for Base {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0.as_str())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Whence {
    Github(Github),
    Base(Base),
}

impl Whence {
    /// The text a label is derived from: a store's last directory, else its repository or its host.
    fn last(&self) -> Option<String> {
        match self {
            Whence::Github(github) => Some(
                github
                    .dir
                    .last()
                    .map_or_else(|| github.repo.clone(), Clone::clone),
            ),
            Whence::Base(Base(url)) => url
                .path_segments()
                .into_iter()
                .flatten()
                .rfind(|segment| !segment.is_empty())
                .and_then(|segment| unescape(segment).ok())
                .or_else(|| url.host_str().map(str::to_owned)),
        }
    }

    /// The label the page gives a store whose link gives none, before it is told apart from the others': the
    /// text of [`Whence::last`] in lower case, each run of other characters one `-`, none at either end, at
    /// most 32 characters.
    fn derived(&self) -> String {
        let mut label = String::new();
        for ch in self.last().unwrap_or_default().to_ascii_lowercase().chars() {
            if ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '_' || ch == '-' {
                label.push(ch);
            } else if !label.ends_with('-') {
                label.push('-');
            }
        }
        let label = label.trim_matches('-');
        if label.is_empty() {
            "store".to_owned()
        } else {
            label.chars().take(32).collect()
        }
    }
}

/// A store to show: where it is, what the link calls it, and the genesis it expects.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Address {
    pub label: Label,
    pub whence: Whence,
    pub pin: Pin,
}

impl Address {
    /// The store the page is served beside: `site`, the page's base URL, with no label and no pin.
    fn beside(site: &str, served: &Served) -> Result<Self, Refused> {
        Ok(Address {
            label: Label::Derived,
            whence: Whence::Base(Base::read(site, served)?),
            pin: Pin::Any,
        })
    }

    /// One store's text, as the fragment holds it after `?`, in a page served as `served`.
    pub fn read(text: &str, served: &Served) -> Result<Self, Refused> {
        if text.len() > LONGEST_STORE {
            return Err(Refused::TooLong);
        }
        let (label, rest) = match text.split_once('=') {
            Some((name, rest)) => (Label::Named(Name::new(name)?), rest),
            None => (Label::Derived, text),
        };
        let (rest, pin) = match rest.rsplit_once('!') {
            Some((rest, genesis)) => (
                rest,
                Pin::Genesis(Hash::new(genesis.to_owned()).map_err(|_| Refused::Genesis)?),
            ),
            None => (rest, Pin::Any),
        };
        let whence = match rest.strip_prefix("gh:") {
            Some(github) => Whence::Github(Github::read(github)?),
            None if rest.starts_with("https:") || rest.starts_with("http:") => {
                Whence::Base(Base::read(rest, served)?)
            }
            None => return Err(Refused::Where),
        };
        Ok(Address { label, whence, pin })
    }

    /// The URL under which the store's `objects/` lies, with its `/`.
    fn base(&self) -> String {
        match &self.whence {
            Whence::Github(github) => github.base(),
            Whence::Base(base) => base.to_string(),
        }
    }

    /// The names of the store's objects, a JSON array (`prodrome manifest` writes it).
    #[must_use]
    pub fn index_url(&self) -> String {
        format!("{}index.json", self.base())
    }

    #[must_use]
    pub fn object_url(&self, name: &Hash) -> String {
        format!("{}objects/{}.py", self.base(), name.to_hex())
    }
}

/// The stores a link names: one to [`MOST_STORES`], no two with one label the link wrote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stores {
    first: Address,
    rest: Vec<Address>,
}

impl Stores {
    pub fn new(first: Address, rest: Vec<Address>) -> Result<Self, Refused> {
        let count = 1 + rest.len();
        if count > MOST_STORES {
            return Err(Refused::TooMany(count));
        }
        let mut written = BTreeSet::new();
        for address in std::iter::once(&first).chain(&rest) {
            if let Label::Named(name) = &address.label
                && !written.insert(name)
            {
                return Err(Refused::Twice(name.as_str().to_owned()));
            }
        }
        Ok(Stores { first, rest })
    }

    /// The text after the `?`: stores joined by `&`. Text that names none means the store at `site`, the
    /// page's base URL.
    pub fn read(site: &str, text: &str) -> Result<Self, Refused> {
        Stores::of(site, &Served::of(site), text.split('&'))
    }

    /// The stores that `parts` write, in order; no part that is not empty means the store at `site`.
    fn of<'a>(
        site: &str,
        served: &Served,
        parts: impl IntoIterator<Item = &'a str>,
    ) -> Result<Self, Refused> {
        let mut parts = parts.into_iter().filter(|part| !part.is_empty());
        let Some(first) = parts.next() else {
            return Ok(Stores {
                first: Address::beside(site, served)?,
                rest: Vec::new(),
            });
        };
        let first = Address::read(first, served)?;
        let rest = parts
            .map(|part| Address::read(part, served))
            .collect::<Result<_, _>>()?;
        Stores::new(first, rest)
    }

    /// The stores in the link's order, as [`Stores::labels`] labels them.
    pub fn iter(&self) -> impl Iterator<Item = &Address> {
        std::iter::once(&self.first).chain(&self.rest)
    }

    /// The label of each store, in the link's order: the one its link wrote, else one derived from its place
    /// (`-2`, `-3` and so on where another store holds the derived one).
    #[must_use]
    pub fn labels(&self) -> Vec<Name> {
        let mut taken: BTreeSet<String> = self
            .iter()
            .filter_map(|address| match &address.label {
                Label::Named(name) => Some(name.0.clone()),
                Label::Derived => None,
            })
            .collect();
        self.iter()
            .map(|address| match &address.label {
                Label::Named(name) => name.clone(),
                Label::Derived => {
                    let free = told_apart(&address.whence.derived(), &taken);
                    taken.insert(free.clone());
                    Name(free)
                }
            })
            .collect()
    }
}

/// `base`, or the first of `base-2`, `base-3` and so on that is not in `taken`, within 32 characters.
fn told_apart(base: &str, taken: &BTreeSet<String>) -> String {
    let mut label = base.to_owned();
    let mut n = 1;
    while taken.contains(&label) {
        n += 1;
        let suffix = format!("-{n}");
        let kept: String = base.chars().take(32 - suffix.len()).collect();
        label = kept + &suffix;
    }
    label
}

impl fmt::Display for Stores {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let texts: Vec<String> = self.iter().map(ToString::to_string).collect();
        f.write_str(&texts.join("&"))
    }
}

/// What the page calls a part of the list: a store, or one prodrome of a store that holds several, as `Name`
/// and a genesis make it. 1 to 97 characters of `a-z`, `0-9`, `_` and `-`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Part(String);

impl Part {
    pub fn new(text: &str) -> Result<Self, Refused> {
        let fits = (1..=LONGEST_PART).contains(&text.len())
            && text
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-');
        if fits {
            Ok(Part(text.to_owned()))
        } else {
            Err(Refused::Part(text.to_owned()))
        }
    }

    /// A store's own label.
    #[must_use]
    pub fn of(name: &Name) -> Self {
        Part(name.0.clone())
    }

    /// The part of a store that holds several prodromes: its label, `-`, and the text `genesis` of the
    /// prodrome's genesis, in hex.
    #[must_use]
    pub fn within(name: &Name, genesis: &str) -> Self {
        Part(format!("{}-{genesis}", name.0))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Part {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// A todo in the list: its id, and the part it is read in. The list leaves the part out while it shows one part,
/// and a link that leaves it out names the first row that holds the id.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Key {
    pub part: Option<Part>,
    pub id: TodoId,
}

impl Key {
    fn read(text: &str) -> Result<Self, Refused> {
        let (part, id) = match text.rsplit_once('/') {
            Some((part, id)) => (Some(Part::new(part)?), id),
            None => (None, text),
        };
        let id = TodoId::new(id).map_err(|_| Refused::Todo(id.to_owned()))?;
        Ok(Key { part, id })
    }
}

impl fmt::Display for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.part {
            Some(part) => write!(f, "{part}/{}", self.id.as_str()),
            None => f.write_str(self.id.as_str()),
        }
    }
}

/// What the page shows of the stores.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Route {
    /// The open todos, in the order of their price.
    List,
    /// One todo's text, price, groups, waits and history. The key is well formed; the stores may not hold it.
    Todo(Key),
}

impl Route {
    fn read(text: &str) -> Result<Self, Refused> {
        if matches!(text, "" | "/") {
            return Ok(Route::List);
        }
        let key = text
            .strip_prefix("/todo/")
            .ok_or_else(|| Refused::Route(text.to_owned()))?;
        Key::read(key).map(Route::Todo)
    }
}

impl fmt::Display for Route {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Route::List => f.write_str("/"),
            Route::Todo(key) => write!(f, "/todo/{key}"),
        }
    }
}

/// A todo of a store, as a link names it: the genesis of the store, and the todo's id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Objective {
    pub genesis: Hash,
    pub id: TodoId,
}

impl Objective {
    /// `<genesis>/<id>`, which follows the `+`.
    fn read(text: &str) -> Result<Self, Refused> {
        let refused = || Refused::Objective(format!("+{text}"));
        let (genesis, id) = text.split_once('/').ok_or_else(refused)?;
        Ok(Objective {
            genesis: Hash::new(genesis.to_owned()).map_err(|_| refused())?,
            id: TodoId::new(id).map_err(|_| refused())?,
        })
    }
}

/// What the list is priced under.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pricing {
    /// Each store's todos under that store's own root.
    Own,
    /// All the listed todos under one group of any store.
    Under(Objective),
}

impl Pricing {
    /// The parts of the link that start with `+`: none, or one.
    fn read(parts: &[&str]) -> Result<Self, Refused> {
        match parts {
            [] => Ok(Pricing::Own),
            [one] => Objective::read(&one[1..]).map(Pricing::Under),
            several => Err(Refused::Objective(several.join("&"))),
        }
    }
}

/// What a link asks the page to read: the stores, and what prices their list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scope {
    pub stores: Stores,
    pub pricing: Pricing,
}

/// A page's fragment, `location.hash`: `#<route>[?<store>[&<store>...][&+<genesis>/<id>]]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fragment {
    pub route: Route,
    pub scope: Scope,
}

impl Fragment {
    /// The fragment `hash` of a page served from the base URL `site`.
    pub fn read(site: &str, hash: &str) -> Result<Self, Refused> {
        let fragment = hash.strip_prefix('#').unwrap_or(hash);
        let (route, rest) = fragment.split_once('?').unwrap_or((fragment, ""));
        let (objectives, stores): (Vec<&str>, Vec<&str>) =
            rest.split('&').partition(|part| part.starts_with('+'));
        Ok(Fragment {
            scope: Scope {
                stores: Stores::of(site, &Served::of(site), stores)?,
                pricing: Pricing::read(&objectives)?,
            },
            route: Route::read(route)?,
        })
    }
}

impl fmt::Display for Pricing {
    /// The part that follows the stores, with its `&`: nothing for [`Pricing::Own`].
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Pricing::Own => Ok(()),
            Pricing::Under(Objective { genesis, id }) => {
                write!(f, "&+{}/{}", genesis.to_hex(), id.as_str())
            }
        }
    }
}

impl fmt::Display for Scope {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}", self.stores, self.pricing)
    }
}

impl fmt::Display for Fragment {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "#{}?{}", self.route, self.scope)
    }
}

impl fmt::Display for Address {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Label::Named(Name(name)) = &self.label {
            write!(f, "{name}=")?;
        }
        match &self.whence {
            Whence::Github(github) => write!(f, "{github}")?,
            Whence::Base(base) => write!(f, "{base}")?,
        }
        if let Pin::Genesis(genesis) = &self.pin {
            write!(f, "!{}", genesis.to_hex())?;
        }
        Ok(())
    }
}
