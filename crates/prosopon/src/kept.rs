//! What the device keeps for a program: roots, and the things they rest on. A thing that no root names is not held, so a
//! keep that replaces a root also removes what only that root needed. `web/src/prosopon/device.ts` holds it in the
//! browser's database.
//!
//! A root is on the device exactly when a keep of any tab brought it, no later keep brought a root that takes its place
//! ([`Root::instead`]) or replaced it ([`Given::Replace`]), and no later [`Effect::Forget`](crate::Effect::Forget) ran. A keep of a tab that had opened
//! before a forgetting, and comes after it, brings nothing: that tab starts again. A set that is
//! [`Device::Clearable`](crate::Device::Clearable) can also be cleared by the browser. Two keeps of two tabs give the same
//! in either order, unless one replaces what the other brings. So a program joins what it reads, takes away what is said
//! to be gone, and needs no lock and no version. A program that replaces nothing keeps a set that only grows.
//!
//! It is not a store of the Prodrome: such a store only grows, and what nothing rests on is one of its heads, while a kept
//! set exists to let go of what no root names.
//!
//! Each root says whose its things are ([`Whose`]). A thing that any root said is the person's stays theirs for as long
//! as it is held.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use prodrome_json::{At, FromJson, Refused};
use serde::{Serialize, Serializer};
use sha2::{Digest, Sha256};
use ts_rs::TS;
use viewtree::Whose;
use viewtree::gap::Unkept;

/// A text or bytes to keep. Two things with the same bytes are one.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, TS)]
#[ts(as = "String")]
pub struct Thing(Vec<u8>);

/// A thing's name on every device: the SHA-256 of its bytes.
// It is base64 text on the wire. TypeScript is told so, which lets `writes.wrote` refuse it: there an object is named
// in hex.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, TS)]
#[ts(type = "string & { readonly written?: \"base64\" }")]
pub struct Name([u8; 32]);

/// As base64, as the host stores it.
impl Serialize for Name {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        to.serialize_str(&STANDARD.encode(self.0))
    }
}

impl FromJson for Name {
    fn read(at: At<'_>) -> Result<Self, Refused> {
        let bytes = STANDARD
            .decode(at.read::<String>()?)
            .map_err(|e| Refused::message(&e))?;
        <[u8; 32]>::try_from(bytes)
            .map(Self)
            .map_err(|_| Refused::message(&"a name is 32 bytes"))
    }
}

impl Name {
    #[must_use]
    pub fn to_hex(self) -> String {
        self.0.map(|byte| format!("{byte:02x}")).concat()
    }
}

impl Thing {
    #[must_use]
    pub fn name(&self) -> Name {
        Name(Sha256::digest(&self.0).into())
    }

    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        &self.0
    }

    /// # Errors
    /// The bytes are not a text.
    pub fn text(&self) -> Result<&str, std::str::Utf8Error> {
        std::str::from_utf8(&self.0)
    }
}

/// Its length: a thing may be megabytes, or a secret.
impl std::fmt::Debug for Thing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Thing({} bytes)", self.0.len())
    }
}

impl From<Vec<u8>> for Thing {
    fn from(bytes: Vec<u8>) -> Self {
        Self(bytes)
    }
}

impl From<String> for Thing {
    fn from(text: String) -> Self {
        Self(text.into_bytes())
    }
}

/// As base64, since the bridge to the browser carries text.
impl Serialize for Thing {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        to.serialize_str(&STANDARD.encode(&self.0))
    }
}

impl FromJson for Thing {
    fn read(at: At<'_>) -> Result<Self, Refused> {
        STANDARD
            .decode(at.read::<String>()?)
            .map(Self)
            .map_err(|e| Refused::message(&e))
    }
}

/// A thing with its name. It is named here because the browser's own hash answers later, and a
/// page that closes in between would lose the thing.
#[derive(Debug, Serialize, TS)]
pub struct Named<'a> {
    name: Name,
    thing: &'a Thing,
}

impl<'a> From<&'a Thing> for Named<'a> {
    fn from(thing: &'a Thing) -> Self {
        Self {
            name: thing.name(),
            thing,
        }
    }
}

fn named<S: Serializer>(thing: &Thing, to: S) -> Result<S::Ok, S::Error> {
    Named::from(thing).serialize(to)
}

fn each_named<S: Serializer>(things: &[Thing], to: S) -> Result<S::Ok, S::Error> {
    to.collect_seq(things.iter().map(Named::from))
}

/// A thing held until another root takes its place. The things it rests on are held as long as a root rests on them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct Root {
    #[serde(serialize_with = "named")]
    #[ts(as = "Named<'_>")]
    pub thing: Thing,
    /// Whose the thing and those it rests on are: the person's own, or from outside, as what another sent.
    pub whose: Whose,
    #[serde(serialize_with = "each_named")]
    #[ts(as = "Vec<Named<'_>>")]
    pub rests: Vec<Thing>,
    /// The roots that it takes the place of. They go in the write that brings it, and a root of the same keep stays.
    pub instead: Vec<Name>,
}

impl Root {
    /// One that rests on nothing else and takes no other's place.
    #[must_use]
    pub fn of(whose: Whose, thing: Thing) -> Self {
        Self {
            thing,
            whose,
            rests: Vec::new(),
            instead: Vec::new(),
        }
    }
}

/// A thing that lacks one signature, by the key of the person's device. The program says it before it is signed, because
/// only the device can use its key, and the device answers later.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub struct Unsigned {
    /// What the key signs, as UTF-8.
    pub says: String,
    /// The signature, in lowercase hex, stands between `before` and `after`.
    pub before: String,
    pub after: String,
}

/// What a program gives to the line of a holder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "type")]
#[ts(tag = "type")]
pub enum Given {
    Root(Root),
    /// The device signs it. Another holder gets it only as a thing with its signature.
    Unsigned(Unsigned),
    /// If `root` is still a root on the device, `by` takes its place, and otherwise nothing happens. So of two that replace
    /// one root the first wins, whichever tab it is in, and [`Line::Gone`] tells every tab which one it was. No other holder
    /// is given one.
    Replace {
        root: Name,
        by: Vec<Root>,
    },
}

/// What a page knows by itself and keeps on its device, beside what it shares, as one value. The value only grows, so a
/// device that has an earlier fact and a later one reads as the later one, and no program says which replaces which.
///
/// Laws: [`join`](Self::join) is associative and commutative, a value joined with itself is that value, and so is a value
/// joined with the default. The things of a value's [`roots`](Self::roots) say that value.
pub trait Facts: Clone + Default {
    /// What `thing` says, if it is one of these facts. Any thing on the device is asked.
    fn read(thing: &Thing) -> Option<Self>;
    /// All that both say.
    #[must_use]
    fn join(self, other: Self) -> Self;
    /// What these things say together. No things say the default.
    fn of<'a>(things: impl IntoIterator<Item = &'a Thing>) -> Self {
        let facts = things.into_iter().filter_map(Self::read);
        facts.fold(Self::default(), Self::join)
    }
    /// How the value is kept. A root needs no [`instead`](Root::instead): what holds the value fills it in.
    fn roots(&self) -> Vec<Root>;
}

/// What the device held when the page opened: a part of the program's flags, so its first picture
/// is of what is held.
#[derive(Debug, Clone, PartialEq, Eq, FromJson, Serialize, TS)]
#[serde(tag = "type")]
#[ts(tag = "type")]
pub enum Device {
    /// The browser promised not to clear them by itself.
    Lasting { things: Vec<Thing> },
    /// The browser made no promise, and may clear them when space runs low.
    Clearable { things: Vec<Thing> },
    /// This page can keep nothing: the browser does not let it, as in some private windows, or the
    /// device is full. The answer to a keep says which.
    Barred,
}

impl Device {
    #[must_use]
    pub fn things(&self) -> &[Thing] {
        match self {
            Self::Lasting { things } | Self::Clearable { things } => things,
            Self::Barred => &[],
        }
    }
}

/// What came of a keep or a forgetting. Each does all it says or nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(type = "\"Kept\" | Unkept")]
pub enum Keeping {
    /// It is done, and stays so after the page is killed.
    Kept,
    #[serde(untagged)]
    Unkept(Unkept),
}

#[derive(FromJson)]
enum Done {
    Kept,
}

impl FromJson for Keeping {
    fn read(at: At<'_>) -> Result<Self, Refused> {
        at.read::<Done>()
            .map(|Done::Kept| Self::Kept)
            .or_else(|_| at.read().map(Self::Unkept))
    }
}

/// What the line to a holder of things says: this device, or another person's program behind a relay
/// (`web/src/prosopon/line.ts`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, FromJson, TS)]
#[serde(tag = "type")]
#[ts(tag = "type")]
pub enum Line {
    /// The line opened and brings `things`. What went before and did not arrive goes again.
    Opened { things: Vec<Thing> },
    /// The holder brings `things`.
    Heard { things: Vec<Thing> },
    /// The device holds the things of these names no more, because a root was replaced. No other holder says it.
    Gone { names: Vec<Name> },
    /// The far end of the line has `things`, which the program gave it.
    Took { things: Vec<Thing> },
    /// The device's key signed what the program asked it to sign: `things`. The device does not keep them by that.
    Signed { things: Vec<Thing> },
}
