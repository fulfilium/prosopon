//! Parts of a page that name no application. See the README.
#![forbid(unsafe_code)]

pub mod action_sheet;
pub mod button;
pub mod catalogue;
pub mod checkbox;
pub mod choice;
pub mod code;
pub mod contract;
pub mod destinations;
pub mod disclosure;
pub mod field;
pub mod film;
pub mod folds;
pub mod go;
pub mod inset;
pub mod instant;
pub mod item;
pub mod label;
pub mod laws;
pub mod layers;
pub mod layout;
pub mod lists;
pub mod look;
pub mod motion;
pub mod offers;
pub mod scale;
pub mod senses;
pub mod sentence;
pub mod settle;
pub mod sheet;
pub mod shell;
pub mod stack;
pub mod stylesheet;
pub mod talk;
pub mod title;
pub mod toggle;
pub mod topline;
mod typst_design;
pub mod unfolds;

pub use action_sheet::{Action, Actions, action_sheet};
pub use button::{Tone, button, button_unavailable, button_waiting};
pub use catalogue::Catalogued;
pub use checkbox::{Tick, checkbox};
pub use choice::{Chosen, chips, choice, choice_of_lines};
pub use code::{Code, TooLong, code};
pub use destinations::{Here, destinations};
pub use disclosure::{Disclosure, Fold, Press};
#[doc(hidden)]
pub use field::AnyKind;
pub use field::{Case, Date, Days, Field, Heard, Keyed, Kind, Said, Typed, Unkeyed, entry, field};
pub use film::{Shape, film};
pub use folds::Folds;
pub use go::Go;
pub use inset::Inset;
pub use instant::instant;
pub use item::{Item, item};
pub use label::{Count, Label, Shows, label};
pub use layers::{Focus, Key, Layer, LayerId, Layers, Opener, Told};
pub use layout::{
    Layout, Rows, column, halves, numbered, row, rows, section, stack, tiles, wide_tiles,
};
pub use lists::{Answered, Empty, Pile, grouped, list, waiting};
pub use offers::{Can, Keyboard, Keys, Offers, Pressed, Row, Verb};
pub use partnames::gap::{line, pinned};
pub use scale::{Places, Sign, Steps, steps};
pub use scene::Share;
pub use senses::{heard_news, heard_only, seen_only};
pub use sentence::{Sentence, Telling, link, sentence};
pub use settle::Settle;
pub use sheet::{Edge, Seat, Sheet};
pub use shell::{Back, Bar, Body, Shell, Write, page};
pub use talk::{Bubble, By, Content, Filling, Message, Reached, Tap, talk};
pub use title::{Time, Title};
pub use toggle::{Role, Switch, toggle};
pub use topline::{Matter, News, Topline};
pub use unfolds::{Unfolds, unfolds};
