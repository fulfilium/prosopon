//! What each page of the five applications draws, and the one program that draws it. A link is the application's own
//! print; a mention of another application is data (`story`).

use std::marker::PhantomData;
use std::num::NonZeroU8;

use components::{
    Back, Body, Can, Field, Go, Keyboard, Pressed, Telling, Title, Typed, Unkeyed, Verb, Write,
    button, column, item, offers, page, rows, sentence,
};
use prodrome_json::FromJson;
use prosopon::{Device, Facts, Keeping, Never, Thing, ToastKind};
use prosopon_todos::Mention;
use serde::Serialize;
use tiles::{Address, Application, named};
use tileshost::Written;
use viewtree::asks::Handle;
use viewtree::gap::Mark;
use viewtree::host::Hosted;
use viewtree::node::el;
use viewtree::subs::Subs;
use viewtree::{Node, Program, Stroke, Tag};

use crate::apps::calendar::Calendar;
use crate::apps::inbox::Inbox;
use crate::apps::mail::Mail;
use crate::apps::secretary::Secretary;
use crate::apps::settings::Settings;
use crate::drafts::Drafts;
use crate::story::{About, BRIEF, CARDS, DAYS, GREETING, LETTERS, SETTINGS, Story, Wish, event_of};

/// What the desktop says to each page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, FromJson)]
pub struct Around {
    pub story: Story,
    /// The addresses of the desktop that are open, which a list marks.
    pub open: Vec<String>,
}

/// What the page of a talk asks of the desk.
#[derive(Debug, Clone, Serialize, serde::Deserialize)]
#[serde(tag = "type")]
pub enum Asked {
    Wish { about: About, wish: Wish },
    Say { about: About, words: String },
}

/// The key of a talk's page: the words begin.
const WRITE: Verb = Verb::new("Write", &[Stroke::Char('w')]);

#[derive(Debug, Clone)]
pub enum Msg {
    Write,
    Keys(Pressed<Msg>),
    Around(Around),
    Wish(About, Wish),
    /// The words in the field of the page's talk.
    Typed(Typed),
    /// The words in the field are sent.
    Send(About),
    /// The device holds more than it did: another tab, or this document before the page was mounted.
    Changed(Vec<Thing>),
    Kept(Keeping),
    /// The desk answered; what it changed comes with the next `Around`.
    Sent,
}

/// The ask of everything that is answered.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Sent {
    Sent,
}

viewtree::kinded!(Sent: Sent);

pub type Effect = prosopon::Effect<Sent, Asked, Never>;
type Slot = prosopon::Slot<Never, Sent, Sent>;

#[derive(Clone)]
pub struct Model<P> {
    page: P,
    around: Around,
    drafts: Drafts,
    keyboard: Keyboard,
}

/// A page that the program [`Reader`] draws.
pub trait Drawn: Address + Application + Clone + 'static {
    /// The talk the page is, which is written in.
    fn talk(&self) -> Option<About> {
        None
    }
    /// `words` are those of the field of a talk.
    fn view(&self, around: &Around, words: &str) -> Node<Msg>;
}

pub struct Reader<P>(PhantomData<P>);

impl<P: Drawn> Program for Reader<P> {
    type Model = Model<P>;
    type Msg = Msg;
    type Effect = Effect;
    /// Which page it is, and what the device held when the document opened.
    type Flags = (Written<P>, Device);
    type Slot = Slot;
    type Sub = prosopon::Sub<Never>;

    fn init((Written(page), device): (Written<P>, Device)) -> (Model<P>, Vec<Effect>) {
        let around = Around {
            story: Story {
                todos: Vec::new(),
                talks: Vec::new(),
            },
            open: Vec::new(),
        };
        let drafts = Drafts::of(device.things());
        let model = Model {
            page,
            around,
            drafts,
            keyboard: Keyboard::default(),
        };
        (model, Vec::new())
    }

    fn update(model: &mut Model<P>, msg: Msg) -> Vec<Effect> {
        let at = model.page.print();
        match msg {
            Msg::Around(around) => model.around = around,
            Msg::Write => {
                return model
                    .page
                    .talk()
                    .map(|about| prosopon::Effect::Focus {
                        field: field_of(about),
                    })
                    .into_iter()
                    .collect();
            }
            Msg::Keys(pressed) => {
                if let Some(msg) = model.keyboard.heard(pressed) {
                    return Self::update(model, msg);
                }
            }
            Msg::Wish(about, wish) => return vec![post(Asked::Wish { about, wish })],
            Msg::Typed(typed) => return vec![keep(model.drafts.typed(&at, typed.0))],
            Msg::Send(about) => {
                let words = model.drafts.words(&at).trim().to_owned();
                let cleared = keep(model.drafts.typed(&at, String::new()));
                return vec![cleared, post(Asked::Say { about, words })];
            }
            Msg::Changed(things) => {
                let held = std::mem::take(&mut model.drafts);
                model.drafts = held.join(Drafts::of(&things));
            }
            Msg::Kept(Keeping::Unkept(_)) => {
                return vec![prosopon::Effect::Toast {
                    words: "Not kept on this device.".into(),
                    kind: ToastKind::Error,
                }];
            }
            Msg::Kept(Keeping::Kept) | Msg::Sent => {}
        }
        Vec::new()
    }

    fn subscriptions(model: &Model<P>) -> Subs<Slot, prosopon::Sub<Never>> {
        model
            .page
            .talk()
            .map(|_| prosopon::device(Sent::Sent))
            .into_iter()
            .collect()
    }

    fn view(model: &Model<P>) -> Node<Msg> {
        let words = model.drafts.words(&model.page.print());
        let page = model.page.view(&model.around, words);
        if model.page.talk().is_none() {
            return page;
        }
        let keys = model
            .keyboard
            .over(offers![WRITE => Can::now(Msg::Write)], Msg::Keys);
        keys.hears(el(Tag::Div).child(page)).node()
    }
}

fn post(body: Asked) -> Effect {
    prosopon::Effect::Post {
        ask: Sent::Sent,
        path: "/story".into(),
        body,
    }
}

fn keep(root: prosopon::Root) -> Effect {
    prosopon::Effect::Keep {
        ask: Sent::Sent,
        roots: vec![root],
    }
}

impl<P: Drawn> Hosted for Reader<P> {
    type Told = prosopon::Effect<Handle, Asked, Never>;

    fn told(effect: Effect, ask: impl FnMut(Slot) -> Handle) -> Self::Told {
        prosopon::told(effect, ask)
    }

    type Input = prosopon::Input<Around, Handle, Handle, Handle, viewtree::Beside>;
    fn input(input: Self::Input, slot: impl FnOnce(Handle) -> Option<Slot>) -> Option<Msg> {
        match input.resolve(slot)? {
            prosopon::Input::Context(around) => Some(Msg::Around(around)),
            prosopon::Input::Answered {
                ask: Sent::Sent, ..
            } => Some(Msg::Sent),
            prosopon::Input::Kept {
                ask: Sent::Sent,
                keeping,
            } => Some(Msg::Kept(keeping)),
            prosopon::Input::Changed {
                ask: Sent::Sent,
                things,
                ..
            } => Some(Msg::Changed(things)),
            prosopon::Input::Held { ask, .. } => match ask {},
            // A tile's program keeps no place in the address, which the desktop does, and the device is no stream of
            // frames.
            prosopon::Input::Moved { .. }
            | prosopon::Input::Heard {
                ask: Sent::Sent, ..
            }
            | prosopon::Input::Opened { ask: Sent::Sent }
            | prosopon::Input::Lost { ask: Sent::Sent } => None,
        }
    }

    type Reply = prosopon::Reply<Handle, Handle>;
    fn reply(
        reply: Self::Reply,
        _: Vec<u8>,
        slot: impl FnOnce(Handle) -> Option<Slot>,
    ) -> Option<Msg> {
        reply.resolve(slot).map(|_| Msg::Sent)
    }
}

fn read(words: impl Into<String>) -> Node<Msg> {
    sentence(Telling::Read, words.into())
}

/// A thing of a list, with `facts` under its name, which leads to the page `to` of this application.
fn thing<P: Drawn>(
    around: &Around,
    to: &P,
    title: impl Into<String>,
    facts: Option<String>,
) -> (String, Node<Msg>) {
    let opens = Go::Link(format!("#{}", to.print()));
    let title = Title::new(title.into()).facts(facts);
    let row = item(title);
    let row = if around.open.contains(&named(to)) {
        row.current(opens)
    } else {
        row.opens(opens)
    };
    (to.print(), row.draw(Mark::Quiet))
}

fn listed(title: &str, things: impl IntoIterator<Item = (String, Node<Msg>)>) -> Node<Msg> {
    page(title, Back::Nowhere, rows(things))
}

/// The page titled `title`, with each of `parts` one under another.
fn sheet(title: impl Into<String>, parts: impl IntoIterator<Item = Node<Msg>>) -> Node<Msg> {
    page(title.into(), Back::Nowhere, under(parts))
}

fn under(parts: impl IntoIterator<Item = Node<Msg>>) -> Node<Msg> {
    let parts = parts.into_iter().enumerate();
    column(parts.map(|(i, part)| (format!("part-{i}"), part)))
}

fn gone(title: &str) -> Node<Msg> {
    sheet(title, [read("This is not there.")])
}

fn drawn(mentions: impl IntoIterator<Item = Option<Mention>>) -> impl Iterator<Item = Node<Msg>> {
    mentions.into_iter().flatten().map(|m| m.drawn())
}

impl Drawn for Inbox {
    fn view(&self, around: &Around, _: &str) -> Node<Msg> {
        match *self {
            Inbox::List => {
                let cards = CARDS
                    .iter()
                    .zip(0..)
                    .map(|((title, ..), n)| thing(around, &Inbox::Card(n), *title, None));
                listed("Inbox", cards)
            }
            Inbox::Card(n) => match CARDS.get(usize::from(n)) {
                Some(&(title, words, about)) => {
                    let leads = drawn([around.story.mention(about, &around.story.named(about))]);
                    sheet(title, std::iter::once(read(words)).chain(leads))
                }
                None => gone("Inbox"),
            },
        }
    }
}

impl Drawn for Mail {
    fn view(&self, around: &Around, _: &str) -> Node<Msg> {
        match *self {
            Mail::List => {
                let letters = LETTERS
                    .iter()
                    .zip(0..)
                    .map(|(l, n)| thing(around, &Mail::Letter(n), l.subject, Some(l.from.into())));
                listed("Mail", letters)
            }
            Mail::Letter(n) => match LETTERS.get(usize::from(n)) {
                Some(l) => {
                    let story = &around.story;
                    let leads = drawn([
                        l.todo
                            .and_then(|t| story.mention(About::Todo(t), "The todo it became")),
                        l.event.and_then(|(d, e)| {
                            story.mention(About::Event(d, e), "Where it is in your calendar")
                        }),
                    ]);
                    sheet(
                        l.subject,
                        [read(l.from), read(l.words)].into_iter().chain(leads),
                    )
                }
                None => gone("Mail"),
            },
        }
    }
}

impl Drawn for Calendar {
    fn view(&self, around: &Around, _: &str) -> Node<Msg> {
        match *self {
            Calendar::Days => {
                let days = DAYS.iter().zip(0..).map(|((name, events), d)| {
                    let said: Vec<&str> = events.iter().map(|e| e.what).collect();
                    let said = if said.is_empty() {
                        "Nothing yet".into()
                    } else {
                        said.join(", ")
                    };
                    thing(around, &Calendar::Day(d), *name, Some(said))
                });
                listed("Calendar", days)
            }
            Calendar::Day(d) => match DAYS.get(usize::from(d)) {
                Some(&(name, events)) => {
                    if events.is_empty() {
                        return sheet(name, [read("Nothing yet.")]);
                    }
                    let events = events.iter().zip(0..).map(|(event, e)| {
                        thing(
                            around,
                            &Calendar::Event(d, e),
                            format!("{} {}", event.at, event.what),
                            None,
                        )
                    });
                    sheet(name, [rows(events).into()])
                }
                None => gone("Calendar"),
            },
            Calendar::Event(d, e) => match event_of(d, e) {
                Some((day, event)) => {
                    let letter = event.letter.and_then(|l| {
                        around
                            .story
                            .mention(About::Letter(l), "The mail it came from")
                    });
                    let known = match letter {
                        Some(letter) => letter.drawn(),
                        None => read("Nothing else is known about it."),
                    };
                    sheet(event.what, [read(format!("{day}, {}", event.at)), known])
                }
                None => gone("Calendar"),
            },
        }
    }
}

impl Drawn for Secretary {
    fn talk(&self) -> Option<About> {
        match *self {
            Secretary::Talk(about) => Some(about),
            Secretary::List | Secretary::Brief | Secretary::Part(_) => None,
        }
    }

    fn view(&self, around: &Around, words: &str) -> Node<Msg> {
        let story = &around.story;
        match *self {
            Secretary::List => {
                let brief = thing(
                    around,
                    &Secretary::Brief,
                    "This morning",
                    Some("Five things".into()),
                );
                let talks = story.talks.iter().map(|t| {
                    thing(
                        around,
                        &Secretary::Talk(t.about),
                        format!("About: {}", story.named(t.about)),
                        None,
                    )
                });
                listed("Secretary", std::iter::once(brief).chain(talks))
            }
            Secretary::Brief => {
                let parts = BRIEF
                    .iter()
                    .zip(0..)
                    .map(|((title, ..), n)| thing(around, &Secretary::Part(n), *title, None));
                listed("This morning", parts)
            }
            Secretary::Part(n) => match BRIEF.get(usize::from(n)) {
                Some(&(title, words, about)) => {
                    let leads = drawn([about.and_then(|a| story.mention(a, &story.named(a)))]);
                    sheet(title, std::iter::once(read(words)).chain(leads))
                }
                None => gone("This morning"),
            },
            Secretary::Talk(about) => talk(story, about, words),
        }
    }
}

/// The id of the field of the talk about `about`: one for each talk in the document.
fn field_of(about: About) -> String {
    format!("words-{about}")
}

fn talk(story: &Story, about: About, words: &str) -> Node<Msg> {
    let heading = format!("About: {}", story.named(about));
    let subject = match about {
        About::Todo(_) | About::Letter(_) => story.mention(about, &story.named(about)),
        About::Event(..) | About::Card(_) => None,
    };
    let greeting = story.talk(about).map_or_else(
        || vec![read(format!("Secretary: {GREETING}"))],
        |_| Vec::new(),
    );
    let says = story
        .talk(about)
        .into_iter()
        .flat_map(|t| &t.says)
        .flat_map(|say| {
            let who = if say.mine { "You" } else { "Secretary" };
            let made = say
                .made
                .and_then(|n| story.mention(About::Todo(n), &story.named(About::Todo(n))));
            std::iter::once(read(format!("{who}: {}", say.words))).chain(drawn([made]))
        });
    let wishes = Wish::of(about)
        .iter()
        .map(|&wish| button(wish.words(), Go::Act(Msg::Wish(about, wish))));
    let read = under(drawn([subject]).chain(greeting).chain(says).chain(wishes));
    let lines = Unkeyed::Lines {
        most: NonZeroU8::new(5).unwrap_or(NonZeroU8::MIN),
    };
    let field = Field::new(field_of(about), "Write to the secretary", lines, words);
    let send = if words.trim().is_empty() {
        Err("Write something first".into())
    } else {
        Ok(Go::Act(Msg::Send(about)))
    };
    let write = Write::new(&field, Msg::Typed, "Send", send);
    page(heading, Back::Nowhere, Body::Writing(read, write))
}

impl Drawn for Settings {
    fn view(&self, around: &Around, _: &str) -> Node<Msg> {
        match *self {
            Settings::List => {
                let all = SETTINGS
                    .iter()
                    .zip(0..)
                    .map(|((title, _), n)| thing(around, &Settings::One(n), *title, None));
                listed("Settings", all)
            }
            Settings::One(n) => match SETTINGS.get(usize::from(n)) {
                Some(&(title, words)) => sheet(title, [read(words)]),
                None => gone("Settings"),
            },
        }
    }
}
