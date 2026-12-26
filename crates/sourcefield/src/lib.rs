//! A field of Typst source as a machine: the text, what the worker said of that very text, the completions on offer and the
//! compile in flight. The host (`web/src/prosopon/sourcefield.ts`) hands in what the textarea and the worker say and
//! performs the effects a step returns; the worker answers with the words of `typeset`'s `highlight`, `compile_html`,
//! `complete` and `hover`. An answer about another text changes nothing.
#![forbid(unsafe_code)]

mod runs;
mod said;
pub mod wire;

use clocked::{Events, Machine, Readout, Tick};

pub use said::MAIN;
use said::{Checked, Heard, Offer, Span};
pub use wire::*;

/// The field: see the crate's documentation.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SourceField {
    source: String,
    shade: Option<Said<Vec<Span>>>,
    check: Option<Said<Checked>>,
    /// The last page that compiled, kept while a later text does not, so the preview never empties under the caret.
    shown: Option<String>,
    offer: Offering,
    hover: String,
    /// Where the caret was when the hover was last asked, so the answer can name the word under it.
    hovered_at: u32,
    frame: Frame,
    worker: Worker,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
enum Offering {
    #[default]
    Closed,
    Open {
        offer: Offer,
        chosen: usize,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Said<T> {
    /// The text it is about.
    source: String,
    said: T,
}

/// Keystrokes inside one frame compile once, at the frame's end.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Frame {
    #[default]
    Idle,
    Awaited,
}

/// At most one compile is in flight; the newest text waits behind it and older ones are dropped.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Worker {
    #[default]
    Idle,
    Compiling,
    /// The text moved while compiling: the text held when the answer comes compiles next.
    CompilingThenAgain,
}

/// How many completions the menu lists.
const MENU: usize = 12;

/// Typing a name, or `#` before one, asks for completions; anything else closes them.
fn asks(before: &str) -> bool {
    before
        .chars()
        .last()
        .is_some_and(|c| c.is_alphabetic() || c.is_numeric() || "_.#-".contains(c))
}

/// What a step gathers: whether the reading moved, and the effects in order.
#[derive(Default)]
struct Out {
    drawn: bool,
    effects: Vec<Effect>,
}

impl Out {
    fn drew(&mut self, moved: bool) {
        self.drawn |= moved;
    }

    fn ask(&mut self, ask: Ask) {
        self.effects.push(Effect::Ask { ask });
    }
}

impl SourceField {
    fn key(&mut self, key: Key, caret: u32, out: &mut Out) {
        match (key, &self.offer) {
            (Key::Complete, _) => out.ask(Ask::Complete {
                source: self.source.clone(),
                cursor: caret,
                explicit: true,
            }),
            (Key::Down | Key::Up | Key::Enter | Key::Tab | Key::Escape, Offering::Closed) => {}
            (Key::Down, Offering::Open { .. }) => out.drew(self.chose(1)),
            (Key::Up, Offering::Open { .. }) => out.drew(self.chose(-1)),
            (Key::Enter | Key::Tab, Offering::Open { chosen, .. }) => {
                self.accept(*chosen, caret, out);
            }
            (Key::Escape, Offering::Open { .. }) => out.drew(self.close()),
        }
    }

    fn accept(&mut self, item: usize, caret: u32, out: &mut Out) {
        let Some((source, caret)) = self.taken(caret, item) else {
            return;
        };
        self.close();
        self.typed(source.clone());
        out.drawn = true;
        out.effects.push(Effect::Place { source, caret });
        self.await_frame(out);
    }

    fn describe(&mut self, caret: u32, out: &mut Out) {
        self.hovered_at = caret;
        out.ask(Ask::Hover {
            source: self.source.clone(),
            cursor: caret,
        });
    }

    fn await_frame(&mut self, out: &mut Out) {
        if self.frame == Frame::Idle {
            self.frame = Frame::Awaited;
            out.effects.push(Effect::Frame);
        }
    }

    fn compile(&mut self, out: &mut Out) {
        self.worker = match self.worker {
            Worker::Idle => {
                out.ask(Ask::Compile {
                    source: self.source.clone(),
                });
                Worker::Compiling
            }
            Worker::Compiling | Worker::CompilingThenAgain => Worker::CompilingThenAgain,
        };
    }

    fn heard(&mut self, heard: Heard, out: &mut Out) {
        let same = |s: &str| s == self.source;
        match heard {
            Heard::Compiled {
                source,
                spans,
                checked,
            } => {
                if same(&source) {
                    if let Checked::Html { html, .. } = &checked {
                        self.shown = Some(html.clone());
                        out.effects.push(Effect::Preview { html: html.clone() });
                    }
                    self.shade = Some(Said {
                        source: source.clone(),
                        said: spans,
                    });
                    self.check = Some(Said {
                        source,
                        said: checked,
                    });
                    out.drawn = true;
                }
                match std::mem::take(&mut self.worker) {
                    Worker::CompilingThenAgain => self.compile(out),
                    Worker::Idle | Worker::Compiling => {}
                }
            }
            Heard::Offered { source, offer } if same(&source) => {
                self.offer = match offer {
                    Some(mut offer) if !offer.items.is_empty() => {
                        offer.items.truncate(MENU);
                        Offering::Open { offer, chosen: 0 }
                    }
                    Some(_) | None => Offering::Closed,
                };
                out.drawn = true;
            }
            Heard::Hovered { source, text } if same(&source) => {
                self.hover = self.named(text);
                out.drawn = true;
            }
            Heard::Offered { .. } | Heard::Hovered { .. } => {}
        }
    }

    /// The text before a caret at UTF-16 offset `caret`.
    fn before(&self, caret: u32) -> String {
        let units: Vec<u16> = self.source.encode_utf16().take(caret as usize).collect();
        String::from_utf16_lossy(&units)
    }

    /// What the typesetter said about the caret, led by the word the caret was on: `total: 7`.
    fn named(&self, said: String) -> String {
        if said.is_empty() {
            return said;
        }
        let units: Vec<u16> = self.source.encode_utf16().collect();
        let at = (self.hovered_at as usize).min(units.len());
        let word = |u: &u16| {
            char::from_u32(u32::from(*u))
                .is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '-')
        };
        let start = units[..at]
            .iter()
            .rposition(|u| !word(u))
            .map_or(0, |i| i + 1);
        let end = units[at..]
            .iter()
            .position(|u| !word(u))
            .map_or(units.len(), |i| at + i);
        match String::from_utf16_lossy(&units[start..end]).as_str() {
            "" => said,
            name => format!("{name}: {said}"),
        }
    }

    fn typed(&mut self, source: String) -> bool {
        if source == self.source {
            return false;
        }
        self.source = source;
        self.hover.clear();
        true
    }

    fn close(&mut self) -> bool {
        std::mem::take(&mut self.offer) != Offering::Closed
    }

    fn chose(&mut self, by: i32) -> bool {
        let Offering::Open { offer, chosen } = &mut self.offer else {
            return false;
        };
        let n = offer.items.len();
        let back = by.unsigned_abs() as usize % n;
        *chosen = if by < 0 {
            (*chosen + n - back) % n
        } else {
            (*chosen + back) % n
        };
        true
    }

    /// The text and the caret after taking item `item` of the offer with the caret at `caret`.
    fn taken(&self, caret: u32, item: usize) -> Option<(String, u32)> {
        let Offering::Open { offer, .. } = &self.offer else {
            return None;
        };
        let item = offer.items.get(item)?;
        let units: Vec<u16> = self.source.encode_utf16().collect();
        let from = (offer.from as usize).min(units.len());
        let caret = (caret as usize).clamp(from, units.len());
        let mut text = units[..from].to_vec();
        text.extend(item.insert.encode_utf16());
        text.extend_from_slice(&units[caret..]);
        Some((
            String::from_utf16_lossy(&text),
            offer.from.saturating_add(item.cursor),
        ))
    }

    /// What the compiler said of the text the field holds now.
    fn checked(&self) -> Option<&Checked> {
        self.check
            .as_ref()
            .filter(|c| c.source == self.source)
            .map(|c| &c.said)
    }

    /// The last page that compiled: what the preview shows.
    #[must_use]
    pub fn shown(&self) -> Option<&str> {
        self.shown.as_deref()
    }
}

impl Machine for SourceField {
    type Clock = Events;
    type In<'t> = Event;
    type Out = Step;

    fn step(&mut self, _: Tick<Events>, event: Event) -> Step {
        let mut out = Out::default();
        match event {
            Event::Opened { source } => {
                if self.typed(source) {
                    out.drawn = true;
                    self.compile(&mut out);
                }
            }
            Event::Input { source, caret } => {
                out.drew(self.typed(source));
                self.await_frame(&mut out);
                if asks(&self.before(caret)) {
                    out.ask(Ask::Complete {
                        source: self.source.clone(),
                        cursor: caret,
                        explicit: false,
                    });
                } else {
                    out.drew(self.close());
                }
            }
            Event::Key { key, caret } => self.key(key, caret, &mut out),
            Event::Picked { item, caret } => self.accept(item as usize, caret, &mut out),
            Event::Clicked { caret } => {
                out.drew(self.close());
                self.describe(caret, &mut out);
            }
            Event::Arrowed { caret } => match self.offer {
                Offering::Closed => self.describe(caret, &mut out),
                Offering::Open { .. } => {}
            },
            Event::Blurred => out.drew(self.close()),
            Event::Framed => {
                self.frame = Frame::Idle;
                self.compile(&mut out);
            }
            Event::Answered { answer } => self.heard(answer.heard(), &mut out),
        }
        Step {
            reading: out.drawn.then(|| self.reading()),
            effects: out.effects,
        }
    }
}

impl Readout for SourceField {
    type Reading = Reading;

    fn reading(&self) -> Reading {
        let checked = self.checked();
        let (problems, dropped) = match checked {
            Some(Checked::Failed { problems }) => (problems.as_slice(), &[][..]),
            Some(Checked::Html { warnings, .. }) => (&[][..], warnings.as_slice()),
            None => (&[][..], &[][..]),
        };
        let spans = self
            .shade
            .as_ref()
            .filter(|s| s.source == self.source)
            .map_or(&[][..], |s| s.said.as_slice());
        Reading {
            runs: runs::runs(&self.source, spans, problems),
            problems: problems.iter().map(said::Problem::line).collect(),
            dropped: dropped.iter().map(said::Problem::line).collect(),
            menu: match &self.offer {
                Offering::Closed => None,
                Offering::Open { offer, chosen } => Some(Menu {
                    items: offer
                        .items
                        .iter()
                        .map(|i| MenuItem {
                            label: i.label.clone(),
                            detail: i.detail.clone(),
                        })
                        .collect(),
                    chosen: *chosen,
                }),
            },
            hover: self.hover.clone(),
            preview: match checked {
                Some(Checked::Html { .. }) => Preview::Current,
                Some(Checked::Failed { .. }) | None => Preview::Stale,
            },
        }
    }
}

/// The wire's declarations, for the host's generated TypeScript.
pub mod contract {
    use ts_rs::TS;
    use viewtree::contract::module;

    use crate::wire::{
        Answer, Ask, Effect, Event, Key, Menu, MenuItem, Preview, Reading, Run, Step,
    };

    /// The module's text: each declaration names only those before it.
    #[must_use]
    pub fn typescript() -> String {
        module(
            "// GENERATED FROM crates/sourcefield BY `cargo test -p sourcefield --test contract`. DO NOT EDIT.\n",
            [
                Key::decl(),
                Ask::decl(),
                Answer::decl(),
                Event::decl(),
                Effect::decl(),
                Preview::decl(),
                Run::decl(),
                MenuItem::decl(),
                Menu::decl(),
                Reading::decl(),
                Step::decl(),
            ],
        )
    }
}
