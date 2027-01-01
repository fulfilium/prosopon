//! The invented content, and what changes in it: the todos and the talks. What a person asks the secretary changes the
//! todo itself, wherever it is on the screen.

use std::fmt;
use std::str::FromStr;

use prodrome_json::FromJson;
use prosopon_todos::{Mention, Todo, seed};
use serde::{Deserialize, Serialize};
use tileshost::mention;
use ts_rs::TS;

use crate::apps::calendar::Calendar;
use crate::apps::mail::Mail;
use crate::apps::secretary::Secretary;

/// What a talk is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, FromJson, TS)]
#[serde(try_from = "String", into = "String")]
#[ts(type = "string")]
pub enum About {
    Todo(u8),
    Letter(u8),
    Event(u8, u8),
    Card(u8),
}

impl fmt::Display for About {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            About::Todo(n) => write!(f, "todo-{n}"),
            About::Letter(n) => write!(f, "mail-{n}"),
            About::Event(d, e) => write!(f, "event-{d}-{e}"),
            About::Card(n) => write!(f, "card-{n}"),
        }
    }
}

impl FromStr for About {
    type Err = String;

    fn from_str(s: &str) -> Result<About, String> {
        let parsed = s.split_once('-').and_then(|(of, rest)| match of {
            "todo" => rest.parse().ok().map(About::Todo),
            "mail" => rest.parse().ok().map(About::Letter),
            "card" => rest.parse().ok().map(About::Card),
            "event" => rest
                .split_once('-')
                .and_then(|(d, e)| Some(About::Event(d.parse().ok()?, e.parse().ok()?))),
            _ => None,
        });
        parsed
            .filter(|about| about.to_string() == s)
            .ok_or_else(|| s.to_owned())
    }
}

impl TryFrom<String> for About {
    type Error = String;

    fn try_from(s: String) -> Result<About, String> {
        s.parse()
    }
}

impl From<About> for String {
    fn from(about: About) -> String {
        about.to_string()
    }
}

pub struct Letter {
    pub from: &'static str,
    pub subject: &'static str,
    pub words: &'static str,
    pub todo: Option<u8>,
    pub event: Option<(u8, u8)>,
}

const fn letter(
    from: &'static str,
    subject: &'static str,
    words: &'static str,
    todo: Option<u8>,
    event: Option<(u8, u8)>,
) -> Letter {
    Letter {
        from,
        subject,
        words,
        todo,
        event,
    }
}

pub const LETTERS: [Letter; 8] = [
    letter(
        "Harbour Office",
        "Winter ferry times",
        "Dear passengers, from January the first boat leaves at 07:40 and the last one returns at 18:15. Bicycles travel free on weekdays.",
        Some(0),
        Some((1, 0)),
    ),
    letter(
        "Astronomy Club",
        "The telescope",
        "Hello! The next borrower would like it on Saturday. Could you bring it to the hut before noon?",
        Some(1),
        Some((2, 0)),
    ),
    letter(
        "Choir",
        "Songs for spring",
        "We have settled on eleven songs. The list is below, please send it round before Monday.",
        Some(3),
        Some((0, 1)),
    ),
    letter(
        "The Bakery",
        "Your order is ready",
        "Two rye loaves are waiting on the shelf by the door. We close at six.",
        None,
        Some((1, 1)),
    ),
    letter(
        "Library",
        "A book you asked for",
        "The atlas of tides has come back. We will hold it for a week.",
        Some(5),
        None,
    ),
    letter(
        "Garden Circle",
        "Seeds to swap",
        "Bring what you have too much of. Someone always has beans.",
        None,
        None,
    ),
    letter(
        "The Clockmaker",
        "It ticks again",
        "The spring was dusty, nothing worse. Come by any afternoon.",
        None,
        Some((5, 0)),
    ),
    letter(
        "Rowing Club",
        "Boathouse key",
        "The key now hangs behind the blue door, not under the pot.",
        None,
        Some((6, 0)),
    ),
];

pub struct Event {
    pub at: &'static str,
    pub what: &'static str,
    pub letter: Option<u8>,
}

const fn event(at: &'static str, what: &'static str, letter: Option<u8>) -> Event {
    Event { at, what, letter }
}

pub const DAYS: [(&str, &[Event]); 7] = [
    (
        "Thursday 7",
        &[
            event("09:30", "Coffee with the neighbours", None),
            event("18:00", "Choir practice", Some(2)),
        ],
    ),
    (
        "Friday 8",
        &[
            event("07:40", "First ferry", Some(0)),
            event("16:00", "Pick up the bread", Some(3)),
        ],
    ),
    (
        "Saturday 9",
        &[event("11:00", "Bring back the telescope", Some(1))],
    ),
    ("Sunday 10", &[]),
    (
        "Monday 11",
        &[
            event("08:15", "Songs go to the choir", Some(2)),
            event("12:30", "Lunch at the market", None),
            event("19:00", "Stars, if the sky is clear", None),
        ],
    ),
    (
        "Tuesday 12",
        &[event("14:00", "The clock is ready", Some(6))],
    ),
    ("Wednesday 13", &[event("17:30", "Rowing", Some(7))]),
];

/// Each part of this morning's brief, and what it is about.
pub const BRIEF: [(&str, &str, Option<About>); 5] = [
    (
        "The ferry",
        "From January the first boat leaves at 07:40, twenty minutes earlier than now. Your Friday has room for it. The last boat back is at 18:15, so there is time to eat on the island before you return.",
        Some(About::Todo(0)),
    ),
    (
        "The telescope",
        "The next borrower wants it on Saturday before noon. You planned to bring it at eleven. The small eyepiece was not in the case when you last wrote about it.",
        Some(About::Todo(1)),
    ),
    (
        "The choir",
        "The song list is settled: eleven songs. You said you would send it round by Monday, and nobody has asked for it yet.",
        Some(About::Letter(2)),
    ),
    (
        "The weather",
        "Clear and cold until Saturday, then wind from the west. The boat may be late on Sunday. Monday night should be dark enough for stars.",
        None,
    ),
    (
        "What can wait",
        "The shed door, the kettle and the garden lamp. None of them has a date, and none got worse this week.",
        None,
    ),
];

/// What the inbox suggests, and where from.
pub const CARDS: [(&str, &str, About); 3] = [
    (
        "The club wants the telescope by noon",
        "Saturday morning looks free. I can put it at eleven.",
        About::Letter(1),
    ),
    (
        "Shall I put the ferry on Friday?",
        "The first boat leaves at 07:40 and your morning is empty.",
        About::Todo(0),
    ),
    (
        "The library holds a book for a week",
        "It closes early on Wednesday.",
        About::Letter(4),
    ),
];

pub const SETTINGS: [(&str, &str); 3] = [
    (
        "Light or dark",
        "It follows your computer. You can also choose one and keep it.",
    ),
    (
        "What may ring",
        "Only things with a time today. The rest waits in the Inbox.",
    ),
    (
        "Your devices",
        "This one and your phone. Both know the same things.",
    ),
];

/// One line of a talk.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, FromJson)]
pub struct Say {
    pub mine: bool,
    pub words: String,
    /// The todo that the line made.
    pub made: Option<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, FromJson)]
pub struct Talk {
    pub about: About,
    pub says: Vec<Say>,
}

/// What can be asked of the secretary in a talk.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub enum Wish {
    Later,
    Bring,
    Split,
    MakeTodo,
}

impl Wish {
    #[must_use]
    pub fn words(self) -> &'static str {
        match self {
            Wish::Later => "Move it to next week",
            Wish::Bring => "Write down what to bring",
            Wish::Split => "Make the phone call its own todo",
            Wish::MakeTodo => "Make a todo of it",
        }
    }

    /// What may be wished of a talk about `about`.
    #[must_use]
    pub fn of(about: About) -> &'static [Wish] {
        match about {
            About::Todo(_) => &[Wish::Later, Wish::Bring, Wish::Split],
            About::Letter(_) | About::Event(..) | About::Card(_) => &[Wish::MakeTodo],
        }
    }
}

/// Everything a person can change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, FromJson)]
pub struct Story {
    pub todos: Vec<Todo>,
    pub talks: Vec<Talk>,
}

impl Default for Story {
    fn default() -> Story {
        let talk = Talk {
            about: About::Letter(2),
            says: vec![said(
                false,
                "The list is settled. Shall I remind you on Monday?",
            )],
        };
        Story {
            todos: seed(),
            talks: vec![talk],
        }
    }
}

fn said(mine: bool, words: &str) -> Say {
    Say {
        mine,
        words: words.into(),
        made: None,
    }
}

/// What the secretary says before anything is wished of it.
pub const GREETING: &str = "I have read this. What would you like to do?";

impl Story {
    #[must_use]
    pub fn talk(&self, about: About) -> Option<&Talk> {
        self.talks.iter().find(|talk| talk.about == about)
    }

    /// The person wrote `words` in the talk about `about`.
    pub fn said(&mut self, about: About, words: &str) {
        self.exchange(about, said(true, words), said(false, "I have noted that."));
    }

    /// A line of the person's and the secretary's answer to it, in the talk about `about`, which begins with a greeting.
    fn exchange(&mut self, about: About, mine: Say, reply: Say) {
        match self.talks.iter_mut().find(|talk| talk.about == about) {
            Some(talk) => talk.says.extend([mine, reply]),
            None => self.talks.push(Talk {
                about,
                says: vec![said(false, GREETING), mine, reply],
            }),
        }
    }

    /// What is wished of the talk about `about`, and the secretary's answer. Answers the todos it changed.
    pub fn wished(&mut self, about: About, wish: Wish) -> Vec<u8> {
        let next = u8::try_from(self.todos.len()).ok();
        let (answer, made, changed) = match (about, wish) {
            (About::Todo(n), Wish::Later) => match self.todos.get_mut(usize::from(n)) {
                Some(todo) => {
                    todo.when = "Next week".into();
                    ("Done. It is on next week now.", None, vec![n])
                }
                None => return Vec::new(),
            },
            (About::Todo(n), Wish::Bring) => match self.todos.get_mut(usize::from(n)) {
                Some(todo) => {
                    todo.words
                        .push("Bring: the papers, a warm coat and something to eat.".into());
                    (
                        "I wrote it into the todo. Tell me if something is missing.",
                        None,
                        vec![n],
                    )
                }
                None => return Vec::new(),
            },
            (About::Todo(n), Wish::Split) => match (self.todos.get(usize::from(n)), next) {
                (Some(todo), Some(new)) => {
                    let call = Todo::new(
                        &format!("Phone first: {}", todo.title.to_lowercase()),
                        &todo.when,
                        "Ask when it suits them, before you do the rest.",
                    );
                    self.todos.push(call);
                    ("The call is a todo of its own now.", Some(new), vec![new])
                }
                (_, _) => return Vec::new(),
            },
            (about, Wish::MakeTodo) => match next {
                Some(new) => {
                    let title = format!("Answer: {}", self.named(about));
                    self.todos
                        .push(Todo::new(&title, "No date", "Made from the mail."));
                    ("It is in your todos.", Some(new), vec![new])
                }
                None => return Vec::new(),
            },
            (
                About::Letter(_) | About::Event(..) | About::Card(_),
                Wish::Later | Wish::Bring | Wish::Split,
            ) => {
                return Vec::new();
            }
        };
        let reply = Say {
            made,
            ..said(false, answer)
        };
        let mine = said(true, wish.words());
        self.exchange(about, mine, reply);
        changed
    }

    /// What the thing that `about` names is called.
    #[must_use]
    pub fn named(&self, about: About) -> String {
        let gone = || "What is not there".to_owned();
        match about {
            About::Todo(n) => self
                .todos
                .get(usize::from(n))
                .map_or_else(gone, |t| t.title.clone()),
            About::Letter(n) => LETTERS
                .get(usize::from(n))
                .map_or_else(gone, |l| l.subject.to_owned()),
            About::Event(d, e) => event_of(d, e).map_or_else(gone, |(_, ev)| ev.what.to_owned()),
            About::Card(n) => CARDS
                .get(usize::from(n))
                .map_or_else(gone, |c| c.0.to_owned()),
        }
    }

    /// A mention of the thing `about`, saying `words` on the link and what is behind it. Where the words are the
    /// thing's name, the line under them says the rest.
    #[must_use]
    pub fn mention(&self, about: About, words: &str) -> Option<Mention> {
        let (href, behind, rest) = match about {
            About::Todo(n) => {
                let todo = self.todos.get(usize::from(n))?;
                let said = todo.said();
                let behind = format!("{}, {said}", todo.title);
                (mention(&prosopon_todos::Page::Todo(n)), behind, said)
            }
            About::Letter(n) => {
                let letter = LETTERS.get(usize::from(n))?;
                let behind = format!("{}: {}", letter.from, letter.subject);
                (mention(&Mail::Letter(n)), behind, letter.from.into())
            }
            About::Event(d, e) => {
                let (day, event) = event_of(d, e)?;
                let behind = format!("{day}, {}", event.at);
                (mention(&Calendar::Event(d, e)), behind.clone(), behind)
            }
            About::Card(n) => {
                let card = CARDS.get(usize::from(n))?;
                (
                    mention(&crate::apps::inbox::Inbox::Card(n)),
                    card.0.to_owned(),
                    card.1.to_owned(),
                )
            }
        };
        let behind = if words == self.named(about) {
            rest
        } else {
            behind
        };
        Some(Mention {
            href,
            words: words.into(),
            behind,
        })
    }

    /// A mention of the talk about `about`, where there is one.
    #[must_use]
    pub fn talked(&self, about: About) -> Option<Mention> {
        let last = self.talk(about)?.says.last()?;
        Some(Mention {
            href: mention(&Secretary::Talk(about)),
            words: "What you said about it".into(),
            behind: last.words.clone(),
        })
    }
}

#[must_use]
pub fn event_of(day: u8, event: u8) -> Option<(&'static str, &'static Event)> {
    let (name, events) = DAYS.get(usize::from(day))?;
    Some((name, events.get(usize::from(event))?))
}
