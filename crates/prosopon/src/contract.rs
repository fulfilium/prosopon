//! The types a program and its host exchange, as TypeScript, with the application's types as
//! parameters: what `web/src/prosopon` reads, written by `tests/contract.rs`.

use ts_rs::TS;
use viewtree::Text;
use viewtree::contract::{declares_in, module};

use crate::letters::{Answered, Asked, LetGo, Letter};
use crate::{
    Behind, Device, Effect, Given, Input, Keeping, Line, Name, Named, Never, Nothing, Politeness,
    Reply, Root, Sub, Thing, ToastKind, Unsigned, Waits,
};

/// Each declaration, which names no type but those that follow it, its own parameters and the
/// view tree's.
fn declared() -> [String; 23] {
    [
        Never::decl(),
        Behind::decl(),
        Nothing::decl(),
        Thing::decl(),
        Device::decl(),
        Keeping::decl(),
        Name::decl(),
        Named::decl(),
        Root::decl(),
        Unsigned::decl(),
        Given::decl(),
        Line::decl(),
        Letter::decl(),
        Asked::decl(),
        LetGo::decl(),
        Answered::<String>::decl(),
        Reply::<String, String>::decl(),
        Sub::<String, String>::decl(),
        Waits::<String, String>::decl(),
        Politeness::decl(),
        ToastKind::decl(),
        Effect::<String, Never, Never>::decl(),
        Input::<Never, String, String, String, Text>::decl(),
    ]
}

/// The module's text.
#[must_use]
pub fn typescript() -> String {
    let mut out = module(
        "// GENERATED FROM crates/prosopon BY `cargo test -p prosopon --test contract`. DO NOT EDIT.\nimport type { Answer, At, Reading, Scroll, Unkept, Verdicts, Whose } from \"./viewtree\"\n",
        declared(),
    );
    out.push_str(&crate::verdict::typescript());
    out
}

/// Whether this module declares the type that `decl` declares, so an application's own contract
/// does not declare it again.
#[must_use]
pub fn declares(decl: &str) -> bool {
    declares_in(&declared(), decl)
}
