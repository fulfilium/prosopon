//! What crosses the browser's boundary: the events the page feeds the circuit, the effects it asks the host for, and the
//! reading the host draws. Offsets are UTF-16 units, which is what a textarea's selection counts in.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// What the textarea and the worker say.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, TS)]
#[serde(tag = "type")]
#[ts(rename = "SourceEvent")]
pub enum Event {
    /// The page's text: the field opens on it, or the page's text moved.
    Opened {
        source: String,
    },
    /// The person typed; `caret` is where the selection starts.
    Input {
        source: String,
        caret: u32,
    },
    Key {
        key: Key,
        caret: u32,
    },
    Clicked {
        caret: u32,
    },
    /// An arrow key came up.
    Arrowed {
        caret: u32,
    },
    Blurred,
    /// The person took item `item` of the menu.
    Picked {
        item: u32,
        caret: u32,
    },
    /// The frame a `Frame` effect waits for has come.
    Framed,
    Answered {
        answer: Answer,
    },
}

/// A key the field may take; the host sends no other.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, TS)]
#[ts(rename = "SourceKey")]
pub enum Key {
    Down,
    Up,
    Enter,
    Tab,
    Escape,
    /// Control and space: complete here.
    Complete,
}

/// What the field asks the host to do once.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "type")]
#[ts(rename = "SourceEffect")]
pub enum Effect {
    /// Answered with `Framed` at the next animation frame.
    Frame,
    /// Answered with `Answered`.
    Ask { ask: Ask },
    /// The textarea holds `source` with the caret at `caret`: a completion was taken.
    Place { source: String, caret: u32 },
    /// The preview shows `html`, a page that compiled.
    Preview { html: String },
}

/// What the worker is asked. `Complete` and `Hover` are answered with the same `source`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type")]
#[ts(rename = "SourceAsk")]
pub enum Ask {
    /// Shade and check the text, answered with `Compiled` and the same `at`.
    Compile {
        #[ts(type = "number")]
        at: u64,
        source: String,
    },
    Complete {
        source: String,
        cursor: u32,
        explicit: bool,
    },
    Hover {
        source: String,
        cursor: u32,
    },
}

/// What the worker answers. Its words are the typesetter's own JSON, as text: the circuit parses them once, here, so a
/// host holds no decoder and a shape it does not know is a refused text and not an exception.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, TS)]
#[serde(tag = "type")]
#[ts(rename = "SourceAnswer")]
pub enum Answer {
    /// `spans` is the typesetter's `highlight` and `compiled` its `compile_html`.
    Compiled {
        #[ts(type = "number")]
        at: u64,
        spans: String,
        compiled: String,
    },
    /// `offer` is the typesetter's `complete`: an object, or `null`.
    Offered { source: String, offer: String },
    /// `hover` is the typesetter's `hover`: an object, or `null`.
    Hovered { source: String, hover: String },
    /// The worker could not answer `ask`: it was too slow, or it broke.
    Unanswered { ask: Ask, why: String },
}

/// What one step changed: the reading to draw where it moved, and the effects in order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(rename = "SourceStep")]
pub struct Step {
    pub reading: Option<Reading>,
    pub effects: Vec<Effect>,
}

/// What the browser draws.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(rename = "SourceReading")]
pub struct Reading {
    pub runs: Vec<Run>,
    pub problems: Vec<String>,
    pub dropped: Vec<String>,
    pub menu: Option<Menu>,
    pub hover: String,
    pub preview: Preview,
}

/// Whether the page the preview shows is of the text in the field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(rename = "SourcePreview")]
pub enum Preview {
    Current,
    /// The text moved, or does not compile: the preview is the last page that did.
    Stale,
}

/// A stretch of the text drawn alike.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(rename = "SourceRun")]
pub struct Run {
    pub text: String,
    /// The typesetter's CSS class for the syntax here.
    pub tag: Option<String>,
    /// A problem the compiler named is here.
    pub marked: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(rename = "SourceMenu")]
pub struct Menu {
    pub items: Vec<MenuItem>,
    pub chosen: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(rename = "SourceMenuItem")]
pub struct MenuItem {
    pub label: String,
    pub detail: Option<String>,
}
