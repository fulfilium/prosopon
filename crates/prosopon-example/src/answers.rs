//! The Answers page: a talk with a kitchen that answers in more than words. A message holds what [`Said`] is: words, steps
//! that fold away over a table, a picture, a question with two acts, and an answer that is still being written.

use std::collections::BTreeMap;

use crate::talk::Opening;
use components::{
    Answered, Back, Body, Bubble, By, Content, Disclosure, Field, Fold, Go, Heard, Keyed, Message,
    Reached, Tap, Telling, Write, button, column, label, numbered, page as shell, row, sentence,
    talk,
};
use partnames::gap::Mark;
use partnames::optic::Optic;
use prodrome_json::FromJson;
use prosopon::{Never, Reply};
use viewtree::answer::NO_ANSWER;
use viewtree::host::Hosted;
use viewtree::{Answer, Attr, Beside, Handle, Moment, Node, Program, Subs, view};

/// Where questions are posted, and where each answer is written.
const PATH: &str = "/answers";
/// Where what the person chose is posted.
const CHOICE: &str = "/answers/choice";

/// What a person can answer the kitchen's question.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Choice {
    Change,
    Leave,
}

impl Choice {
    const ALL: [Choice; 2] = [Choice::Change, Choice::Leave];

    fn name(self) -> &'static str {
        match self {
            Choice::Change => "change",
            Choice::Leave => "leave",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Choice::Change => "Change it",
            Choice::Leave => "Leave it",
        }
    }

    fn done(self) -> &'static str {
        match self {
            Choice::Change => "You changed it.",
            Choice::Leave => "You left it as it was.",
        }
    }
}

/// How far the kitchen's question is decided.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Decision {
    Open,
    Sending(Choice),
    /// The kitchen refused the last choice, so nothing was changed.
    Refused,
    /// Nobody said whether the choice was taken, so only the same one can follow.
    Unheard(Choice),
    Made(Choice),
}

/// What a message holds.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum Said {
    Words(String),
    Worked(Fold),
    Pears,
    Asked(Decision),
    /// As far as it is written.
    Writing(String),
    Written(String),
    /// The kitchen stopped before the end, or the person asked for something else.
    Stopped(String),
}

/// What a person can do in a message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    Flip,
    Choose(Choice),
}

impl Content for Said {
    type Act = Act;
    fn drawn(&self) -> Bubble<Act> {
        match self {
            Said::Words(words) => Bubble::Words(words.clone()),
            Said::Worked(fold) => Bubble::Drawn(worked(*fold)),
            Said::Pears => Bubble::Drawn(column([
                (
                    "picture",
                    view! { Img { Attr::Src => "pears.svg", Attr::Alt => "Two pears, one of them cut in half" } },
                ),
                ("words", label("Cut them like this.")),
            ])),
            Said::Asked(decision) => Bubble::Drawn(asked(*decision)),
            Said::Writing(words) if words.is_empty() => Bubble::Growing(label("Writing…")),
            Said::Writing(words) => Bubble::Growing(label(words.clone())),
            Said::Written(words) => Bubble::Drawn(label(words.clone())),
            Said::Stopped(words) => Bubble::Drawn(column(
                (!words.is_empty())
                    .then(|| ("words", label(words.clone())))
                    .into_iter()
                    .chain([(
                        "stopped",
                        sentence(Telling::Note, "The answer stopped here."),
                    )]),
            )),
        }
    }
}

/// The steps the kitchen took, which fold away, and what it found.
fn worked(fold: Fold) -> Node<Act> {
    let amounts = [
        ["Rolled oats", "80 g", "40 g", "¾ cup, not packed"],
        ["Milk", "500 ml", "250 ml", "warm, not hot"],
        ["Pears", "2", "1", "ripe, with the skin on"],
    ];
    let head = ["", "For two", "For one", "Note"].map(|name| view! { Th "" [name] });
    let body =
        amounts.map(|cells| view! { Tr "" [cells.map(|cell| view! { Td "" [cell] }).to_vec()] });
    column([
        (
            "steps",
            Disclosure::new("2 steps", fold, "steps").drawn("", Act::Flip, || {
                vec![numbered([
                    ("read", label("Read the recipe for pear porridge")),
                    ("halved", label("Halved each amount")),
                ])]
            }),
        ),
        ("words", label("For one person, take half of each:")),
        (
            "amounts",
            view! { Div "amounts" [view! { Table "" [
                view! { Thead "" [view! { Tr "" [head.to_vec()] }] },
                view! { Tbody "" [body.to_vec()] },
            ] }] },
        ),
    ])
}

fn asked(decision: Decision) -> Node<Act> {
    let acts = |choices: &[Choice]| {
        row(choices.iter().map(|&choice| {
            let go = Go::Act(Act::Choose(choice));
            (choice.name(), button(choice.label(), go))
        }))
    };
    let foot = match decision {
        Decision::Open => vec![("acts", acts(&Choice::ALL))],
        // The button that was pressed is alone while it waits.
        Decision::Sending(choice) => vec![("acts", acts(&[choice]))],
        Decision::Refused => vec![
            ("told", sentence(Telling::Status, "Not sent. Choose again.")),
            ("acts", acts(&Choice::ALL)),
        ],
        Decision::Unheard(choice) => vec![
            ("told", sentence(Telling::Status, NO_ANSWER)),
            ("acts", acts(&[choice])),
        ],
        Decision::Made(choice) => vec![("told", sentence(Telling::Status, choice.done()))],
    };
    column(
        [(
            "question",
            label("Shall I change the recipe for everyone who has it?"),
        )]
        .into_iter()
        .chain(foot),
    )
}

/// How far a question of the person's has got.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Way {
    Sending,
    Sent,
    Refused,
}

#[derive(Debug, Clone)]
enum Line {
    Mine { words: String, way: Way },
    Kitchen(Said),
}

/// The posts, each with the line it is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Ask {
    Sent(u32),
    Chosen(u32, Choice),
}

viewtree::kinded!(Ask: Sent, Chosen);

/// The answer that is written in a line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Hearing {
    Answer(u32),
}

viewtree::kinded!(Hearing: Answer);

/// One piece of an answer.
#[derive(Debug, Clone, FromJson)]
#[serde(tag = "type")]
pub enum Piece {
    More { words: String },
    End,
}

#[derive(Debug, Clone)]
pub enum Msg {
    Typed(String),
    Send,
    Again(u32),
    Sent(u32, Posted),
    Did(u32, Act),
    Chosen(u32, Choice, Posted),
    Wrote(u32, Piece),
    /// No more of the answer comes, and its end did not.
    Lost(u32),
}

/// What became of a post.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Posted {
    Sent,
    Refused,
    /// No verdict came back.
    Unheard,
}

impl From<Answer> for Posted {
    fn from(answer: Answer) -> Self {
        match answer {
            Answer::Done { .. } => Posted::Sent,
            Answer::Refused { .. } => Posted::Refused,
            Answer::Unreached => Posted::Unheard,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Model {
    now: u64,
    draft: String,
    lines: BTreeMap<u32, Line>,
}

impl Model {
    fn add(&mut self, line: Line) -> u32 {
        self.stop();
        let n = self.lines.last_key_value().map_or(0, |(last, _)| last + 1);
        self.lines.insert(n, line);
        n
    }

    /// The answer that is being written. It is the last line, because what is asked or said next stops it.
    fn writing(&self) -> Option<u32> {
        self.lines
            .last_key_value()
            .and_then(|(n, line)| match line {
                Line::Kitchen(Said::Writing(_)) => Some(*n),
                Line::Kitchen(_) | Line::Mine { .. } => None,
            })
    }

    fn stop(&mut self) {
        if let Some(n) = self.writing() {
            write_on(self, n, Said::Stopped);
        }
    }

    /// The question that "Send" would send, or why it sends none.
    fn question(&self) -> Result<String, String> {
        if self.draft.trim().is_empty() {
            Err("Write a message first".into())
        } else {
            Ok(self.draft.clone())
        }
    }
}

type Effect = prosopon::Effect<Ask, String, Never>;
type Slot = prosopon::Slot<Never, Ask, Hearing>;

pub struct Answers;

impl Program for Answers {
    type Model = Model;
    type Msg = Msg;
    type Effect = Effect;
    type Flags = Opening;
    type Slot = Slot;
    type Sub = prosopon::Sub<Never, Never>;

    fn init(Opening { now }: Opening) -> (Model, Vec<Effect>) {
        let mine = |words: &str, way| Line::Mine {
            words: words.into(),
            way,
        };
        let lines = [
            mine("How do I make the pear porridge for one?", Way::Sent),
            Line::Kitchen(Said::Worked(Fold::Shut)),
            Line::Kitchen(Said::Pears),
            Line::Kitchen(Said::Asked(Decision::Open)),
            mine("Can I take oat milk?", Way::Refused),
        ];
        let model = Model {
            now,
            draft: String::new(),
            lines: (0..).zip(lines).collect(),
        };
        (model, Vec::new())
    }

    fn update(model: &mut Model, msg: Msg) -> Vec<Effect> {
        match msg {
            Msg::Typed(words) => model.draft = words,
            Msg::Send => {
                if let Ok(words) = model.question() {
                    model.draft.clear();
                    let n = model.add(Line::Mine {
                        words: words.clone(),
                        way: Way::Sending,
                    });
                    return vec![post(Ask::Sent(n), PATH, words)];
                }
            }
            Msg::Again(n) => {
                model.stop();
                if let Some(Line::Mine { words, way }) = model.lines.get_mut(&n) {
                    *way = Way::Sending;
                    return vec![post(Ask::Sent(n), PATH, words.clone())];
                }
            }
            Msg::Sent(n, posted) => {
                if let Some(Line::Mine { way, .. }) = model.lines.get_mut(&n) {
                    match posted {
                        Posted::Sent => {
                            *way = Way::Sent;
                            model.add(Line::Kitchen(Said::Writing(String::new())));
                        }
                        Posted::Refused | Posted::Unheard => *way = Way::Refused,
                    }
                }
            }
            Msg::Did(n, act) => {
                if let Some(Line::Kitchen(said)) = model.lines.get_mut(&n) {
                    return did(n, said, act);
                }
            }
            Msg::Chosen(n, choice, posted) => {
                if let Some(Line::Kitchen(Said::Asked(decision))) = model.lines.get_mut(&n) {
                    *decision = match posted {
                        Posted::Sent => Decision::Made(choice),
                        Posted::Refused => Decision::Refused,
                        Posted::Unheard => Decision::Unheard(choice),
                    };
                }
            }
            Msg::Wrote(n, piece) => write_on(model, n, |mut words| match piece {
                Piece::More { words: more } => {
                    words.push_str(&more);
                    Said::Writing(words)
                }
                Piece::End => Said::Written(words),
            }),
            Msg::Lost(n) => write_on(model, n, Said::Stopped),
        }
        Vec::new()
    }

    fn view(model: &Model) -> Node<Msg> {
        let said = talk(
            &Lines,
            &model.lines,
            Answered::In,
            0,
            "No messages yet.",
            &model.now,
            |_, line, now| {
                let at = Moment(i64::try_from(*now).unwrap_or(i64::MAX));
                match line {
                    Line::Mine { words, way } => Message {
                        by: By::Me(match way {
                            Way::Sending => Reached::Further("Sending…".into()),
                            // A refused line's mark says it, and nothing is drawn from this.
                            Way::Sent | Way::Refused => Reached::Saved,
                        }),
                        at,
                        said: Said::Words(words.clone()),
                    },
                    Line::Kitchen(said) => Message {
                        by: By::Other("Kitchen".into()),
                        at,
                        said: said.clone(),
                    },
                }
            },
            |n| format!("line-{n}"),
            |n, tap| match tap {
                Tap::Again => Msg::Again(*n),
                Tap::Said(act) => Msg::Did(*n, act),
            },
        );
        let field = Field::new(
            "write",
            "Ask the kitchen",
            Keyed::Line { most: None },
            &model.draft,
        );
        let act = model.question().map(|_| Go::Act(Msg::Send));
        let write = Write::new(&field, heard_in_field, "Send", act);
        shell("Answers", Back::Nowhere, Body::Writing(said, write))
    }

    fn subscriptions(model: &Model) -> Subs<Slot, Self::Sub> {
        model
            .writing()
            .map(|n| prosopon::stream(Hearing::Answer(n), format!("{PATH}/{n}")))
            .into_iter()
            .collect()
    }
}

/// What an act in a message changes, and what it posts.
fn did(n: u32, said: &mut Said, act: Act) -> Vec<Effect> {
    match (said, act) {
        (Said::Worked(fold), Act::Flip) => {
            *fold = fold.flip();
            Vec::new()
        }
        (
            Said::Asked(decision @ (Decision::Open | Decision::Refused | Decision::Unheard(_))),
            Act::Choose(choice),
        ) => {
            *decision = Decision::Sending(choice);
            vec![post(Ask::Chosen(n, choice), CHOICE, choice.name().into())]
        }
        // A press that came before the page showed what the last one did.
        (
            Said::Asked(_)
            | Said::Worked(_)
            | Said::Words(_)
            | Said::Pears
            | Said::Writing(_)
            | Said::Written(_)
            | Said::Stopped(_),
            Act::Flip | Act::Choose(_),
        ) => Vec::new(),
    }
}

/// Makes the words of an answer that is being written into what `then` says of them.
fn write_on(model: &mut Model, n: u32, then: impl FnOnce(String) -> Said) {
    if let Some(Line::Kitchen(said)) = model.lines.get_mut(&n)
        && let Said::Writing(words) = said
    {
        *said = then(std::mem::take(words));
    }
}

fn post(ask: Ask, path: &str, body: String) -> Effect {
    Effect::Post {
        ask,
        path: path.into(),
        body,
    }
}

fn heard_in_field(heard: Heard) -> Msg {
    match heard {
        Heard::Typed(typed) => Msg::Typed(typed.0),
        Heard::Enter => Msg::Send,
        Heard::Escape => Msg::Typed(String::new()),
    }
}

/// The messages, in the order they were said.
struct Lines;

impl Optic<BTreeMap<u32, Line>> for Lines {
    type Key = u32;
    type Focus = Line;
    fn keys(&self, lines: &BTreeMap<u32, Line>) -> Vec<u32> {
        lines.keys().copied().collect()
    }
    fn at<'a>(&self, lines: &'a BTreeMap<u32, Line>, n: &u32) -> Option<&'a Line> {
        lines.get(n)
    }
    fn mark<'a>(&self, lines: &'a BTreeMap<u32, Line>, n: &u32, _now: u64) -> Mark<'a> {
        match lines.get(n) {
            Some(Line::Mine {
                way: Way::Refused, ..
            }) => Mark::Refused { words: "Not sent." },
            Some(
                Line::Mine {
                    way: Way::Sending | Way::Sent,
                    ..
                }
                | Line::Kitchen(_),
            )
            | None => Mark::Quiet,
        }
    }
}

fn heard(input: prosopon::Input<Never, Never, Ask, Hearing>) -> Option<Msg> {
    match input {
        prosopon::Input::Answered {
            ask: Ask::Sent(n),
            answer,
        } => Some(Msg::Sent(n, answer.into())),
        prosopon::Input::Answered {
            ask: Ask::Chosen(n, choice),
            answer,
        } => Some(Msg::Chosen(n, choice, answer.into())),
        // A piece this page cannot read is an answer it cannot go on with.
        prosopon::Input::Heard {
            ask: Hearing::Answer(n),
            frame,
            ..
        } => {
            Some(prodrome_json::from_str(&frame).map_or(Msg::Lost(n), |piece| Msg::Wrote(n, piece)))
        }
        prosopon::Input::Lost {
            ask: Hearing::Answer(n),
        } => Some(Msg::Lost(n)),
        prosopon::Input::Moved { .. }
        | prosopon::Input::Kept { .. }
        | prosopon::Input::Opened { .. }
        | prosopon::Input::Changed { .. } => None,
        prosopon::Input::Context(never) | prosopon::Input::Held { ask: never, .. } => {
            match never {}
        }
    }
}

impl Hosted for Answers {
    type Told = prosopon::Effect<Handle, String, Never>;
    fn told(effect: Effect, ask: impl FnMut(Slot) -> Handle) -> Self::Told {
        prosopon::told(effect, ask)
    }

    type Input = prosopon::Input<Never, Handle, Handle, Handle, Beside>;
    fn input(input: Self::Input, ask: impl FnOnce(Handle) -> Option<Slot>) -> Option<Msg> {
        input.resolve(ask).and_then(|i| heard(i.bare()))
    }

    type Reply = Reply<Handle, Handle>;
    fn reply(
        reply: Self::Reply,
        text: Vec<u8>,
        ask: impl FnOnce(Handle) -> Option<Slot>,
    ) -> Option<Msg> {
        reply.resolve(ask).and_then(|r| heard(r.with(text)))
    }
}
