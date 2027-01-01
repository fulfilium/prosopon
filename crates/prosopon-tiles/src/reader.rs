//! The program of one page: what it says, and the links that lead from it to the pages of other applications.

use std::num::NonZeroU8;

use components::{
    Back, Can, Field, Go, Keyboard, Pressed, Telling, Title, Typed, Unkeyed, Verb, button, column,
    field, item, offers, page, rows, sentence,
};
use prodrome_json::FromJson;
use tiles::Address;
use viewtree::asks::Handle;
use viewtree::gap::Mark;
use viewtree::host::Hosted;
use viewtree::node::{Never, el};
use viewtree::{Node, Program, Stroke, Tag};

use crate::pane::{Nth, Pane};
use crate::told::{Asked, Effect, Told, around, asked};

/// What the desktop says to each page.
#[derive(Debug, Clone, PartialEq, Eq, FromJson)]
pub struct Around {
    /// The page the outline is about.
    pub about: Option<Pane>,
}

/// The page a program is made for.
#[derive(Debug, Clone, FromJson)]
pub struct Flags {
    pub pane: Pane,
    /// Its number among the pages this document made: a note can be made again while the one before leaves, and an element's id is used only once.
    pub made: u32,
}

#[derive(Debug, Clone)]
pub struct Model {
    pane: Pane,
    made: u32,
    around: Around,
    /// What Ada has typed on the note, which only the page holds.
    scratch: String,
    keyboard: Keyboard,
    /// How often this page's key has been pressed.
    marks: u32,
}

/// The key that every page has, so that a person sees which page hears the keys.
const MARK: Verb = Verb::new("Mark", &[Stroke::Char('m')]);

#[derive(Debug, Clone)]
pub enum Msg {
    Around(Around),
    Typed(String),
    Mark,
    Keys(Pressed<Msg>),
}

pub struct Reader;

impl Program for Reader {
    type Model = Model;
    type Msg = Msg;
    type Effect = Effect;
    type Flags = Flags;
    type Slot = Never;
    type Sub = Never;

    fn init(Flags { pane, made }: Flags) -> (Model, Vec<Effect>) {
        let around = Around { about: None };
        let scratch = String::new();
        (
            Model {
                pane,
                made,
                around,
                scratch,
                keyboard: Keyboard::default(),
                marks: 0,
            },
            Vec::new(),
        )
    }

    fn update(model: &mut Model, msg: Msg) -> Vec<Effect> {
        match msg {
            Msg::Around(around) => model.around = around,
            Msg::Typed(words) => model.scratch = words,
            Msg::Mark => model.marks += 1,
            Msg::Keys(pressed) => {
                if let Some(msg) = model.keyboard.heard(pressed) {
                    return Self::update(model, msg);
                }
            }
        }
        Vec::new()
    }

    fn view(model: &Model) -> Node<Msg> {
        let marked = (model.marks > 0).then(|| {
            let words = format!("Marked {} with the key m", model.marks);
            ("marked".to_owned(), read(words))
        });
        let body = column(marked.into_iter().chain([("body".to_owned(), body(model))]));
        let keys = model
            .keyboard
            .over(offers![MARK => Can::now(Msg::Mark)], Msg::Keys);
        keys.hears(el(Tag::Div).child(page(model.pane.title(), Back::Nowhere, body)))
            .node()
    }
}

fn body(model: &Model) -> Node<Msg> {
    let list = |of: fn(Nth) -> Pane| {
        let row = |nth: Nth| {
            let pane = of(nth);
            let opens = Go::Link(pane.link());
            (
                pane.print(),
                item(Title::new(pane.title()))
                    .opens(opens)
                    .draw(Mark::Quiet),
            )
        };
        rows(Nth::ALL.map(row)).into()
    };
    match model.pane {
        Pane::Notes => list(Pane::Note),
        Pane::Letters => list(Pane::Letter),
        Pane::Talks => list(Pane::Talk),
        Pane::Note(nth) => {
            let lines = Unkeyed::Lines { most: MOST };
            let id = format!("scratch-{}", model.made);
            let scratch = Field::new(id, "Ada's scratch", lines, model.scratch.as_str());
            let paragraph = |i| {
                let words = format!(
                    "Paragraph {i} of note {}: Ada writes a line about the example.test project.",
                    nth.number()
                );
                (format!("paragraph-{i}"), read(words))
            };
            column(
                [
                    ("leads".to_owned(), leads(model.pane)),
                    (
                        "scratch".to_owned(),
                        field(&scratch, |Typed(words)| Msg::Typed(words)),
                    ),
                ]
                .into_iter()
                .chain((1..=40).map(paragraph)),
            )
        }
        Pane::Letter(nth) => column([
            (
                "words",
                read(format!(
                    "Dear Ada, this is what your {} note came from. Grace.",
                    nth.word()
                )),
            ),
            ("leads", leads(model.pane)),
        ]),
        Pane::Talk(_) => column([
            ("ada", read("Ada: I read the letter this morning.")),
            ("grace", read("Grace: Then we can finish the note today.")),
            ("leads", leads(model.pane)),
        ]),
        Pane::Outline => match model.around.about {
            Some(about) => column([
                ("about", read(format!("About: {}", about.title()))),
                ("leads", leads(about)),
            ]),
            None => read("It is about no page yet. Open one, and its links stand here."),
        },
    }
}

/// The most lines of the scratch before it scrolls.
const MOST: NonZeroU8 = NonZeroU8::new(6).expect("six is not zero");

fn read(words: impl Into<String>) -> Node<Msg> {
    sentence(Telling::Read, words.into())
}

/// What a page leads to in another application.
fn leads(pane: Pane) -> Node<Msg> {
    let to = |label: &str, pane: Pane| button(label, Go::Link(pane.link()));
    match pane {
        Pane::Note(nth) => to("The letter it came from", Pane::Letter(nth)),
        Pane::Letter(nth) => to("The talk about it", Pane::Talk(nth)),
        Pane::Talk(nth) => to("The note it led to", Pane::Note(nth)),
        Pane::Notes | Pane::Letters | Pane::Talks | Pane::Outline => {
            read("It leads to no page of another application.")
        }
    }
}

impl Hosted for Reader {
    type Told = Asked;
    fn told(effect: Effect, _: impl FnMut(Never) -> Handle) -> Asked {
        asked(effect)
    }

    type Input = Told<Around>;
    fn input(input: Told<Around>, _: impl FnOnce(Handle) -> Option<Never>) -> Option<Msg> {
        around(input).map(Msg::Around)
    }

    type Reply = Never;
    fn reply(reply: Never, _: Vec<u8>, _: impl FnOnce(Handle) -> Option<Never>) -> Option<Msg> {
        match reply {}
    }
}
