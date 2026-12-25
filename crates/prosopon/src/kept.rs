//! What the device keeps for a program: a set of byte strings that only grows, until the person
//! forgets the whole. `web/src/prosopon/device.ts` holds it in the browser's database.
//!
//! What is held is the union of all that was asked to be kept since the last
//! [`Effect::Forget`](crate::Effect::Forget), by any tab. Union has no order and a repeat adds
//! nothing, so a program joins what it reads and needs no lock, no version and no name for a thing.
//! A fact that changes is kept as each state it had, and the reader takes the greatest.
//!
//! Each keep says whose its things are ([`Whose`](viewtree::Whose)). A thing that any keep said is
//! the person's stays theirs: that joins in any order, as the set does.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use prodrome_json::{At, FromJson, Refused};
use serde::{Serialize, Serializer};
use sha2::{Digest, Sha256};
use ts_rs::TS;

/// A text or bytes to keep. Two things with the same bytes are one.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, TS)]
#[ts(as = "String")]
pub struct Thing(Vec<u8>);

/// What a thing is called on every device: the SHA-256 of its bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, TS)]
#[ts(as = "String")]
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

/// A thing as the host is asked to keep it: with its name. It is named here because the browser's own hash answers later,
/// and a page that closes in between would lose the thing.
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

pub(crate) fn named<S: Serializer>(things: &[Thing], to: S) -> Result<S::Ok, S::Error> {
    to.collect_seq(things.iter().map(Named::from))
}

/// What the device held when the page opened: a part of the program's flags, so its first picture
/// is of what is held.
#[derive(Debug, Clone, PartialEq, Eq, FromJson, TS)]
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

/// What came of one [`Effect::Keep`](crate::Effect::Keep), which keeps all of its things or none, or of one
/// [`Effect::Forget`](crate::Effect::Forget), which forgets all or nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, FromJson, TS)]
pub enum Keeping {
    /// It is done, and stays so after the page is killed.
    Kept,
    /// The device has no room for it.
    NoRoom,
    /// The browser does not let the page do it.
    Barred,
}
