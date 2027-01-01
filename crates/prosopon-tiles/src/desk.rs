//! The desktop with the story on it, and what the bar and each page are told.

use components::Here;
use prosopon_todos::Page as TodoPage;
use serde::{Deserialize, Serialize};
use tiles::{Address, Desktop, Home, Measures, Px, Saved, Size, application, named};
use tileshost::{At, Press, Rules, Stage, Step};

use crate::apps::{
    calendar::Calendar, inbox::Inbox, mail::Mail, secretary::Secretary, settings::Settings,
};
use crate::screen::Screen;
use crate::story::{About, BRIEF, DAYS, LETTERS, SETTINGS, Story, event_of};
use crate::views::{Around, Asked};

/// The lengths of the demo's desktop, in pixels at the 16px root.
const RULES: Rules = Rules {
    measures: Measures {
        divider: Px(16),
        bar: Px(24),
        names: Px(48),
        easy: Size {
            w: Px(340),
            h: Px(420),
        },
        tight: Size {
            w: Px(210),
            h: Px(150),
        },
        tall: Px(320),
    },
    tap: Px(44),
    keep: 8,
};

/// What the bar is told: where each application is, and what can be done with the page in focus.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, prodrome_json::FromJson)]
pub struct Beside {
    /// The applications, in the order of the bar: name, address, and whether the person is in it, sees it, or not.
    pub places: Vec<Place>,
    pub acts: Vec<Act>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, prodrome_json::FromJson)]
pub struct Place {
    pub name: String,
    pub address: String,
    pub at: Stands,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, prodrome_json::FromJson)]
pub enum Stands {
    Focused,
    Shown,
    Away,
}

impl From<Stands> for Here {
    fn from(stands: Stands) -> Here {
        match stands {
            Stands::Focused => Here::Focused,
            Stands::Shown => Here::Shown,
            Stands::Away => Here::Away,
        }
    }
}

/// One thing the person can do with the page in focus.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, prodrome_json::FromJson)]
pub enum Act {
    /// Done, or not done where it is already.
    Done { todo: u8, done: bool },
    /// The talk about it, which is a mention: a window that begins at the talk.
    Ask,
    /// Its window is taken apart at it.
    TakeOut,
}

/// The applications, in the order of the bar.
fn applications() -> [(&'static str, Screen); 6] {
    [
        ("Todos", TodoPage::List.into()),
        ("Inbox", Inbox::List.into()),
        ("Mail", Mail::List.into()),
        ("Calendar", Calendar::Days.into()),
        ("Secretary", Secretary::List.into()),
        ("Settings", Settings::List.into()),
    ]
}

/// A desktop, and the story that its pages say. Both are kept on the device.
pub struct Desk {
    pub stage: Stage<Screen>,
    pub story: Story,
}

/// What a device keeps.
#[derive(Serialize, Deserialize)]
struct Kept {
    desktop: Saved<Screen>,
    story: Story,
}

/// The desktop and the story that a device kept, or the todos' list alone and the story as it begins where it kept none
/// that can be read.
#[must_use]
pub fn desk(kept: Option<&str>) -> Desk {
    let kept = kept.and_then(|kept| serde_json::from_str::<Kept>(kept).ok());
    let (desktop, story) = match kept {
        Some(Kept { desktop, story }) => (tiles::load(desktop).ok(), story),
        None => (None, Story::default()),
    };
    let desktop = desktop.unwrap_or_else(|| Desktop::new(&Screen::from(TodoPage::List)));
    let unseen = Size { w: Px(0), h: Px(0) };
    Desk {
        stage: Stage::new(desktop, unseen, RULES),
        story,
    }
}

impl Desk {
    /// What the device keeps, as [`desk`] takes it.
    ///
    /// # Errors
    /// Never: both are plain data.
    pub fn kept(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(&Kept {
            desktop: tiles::save(self.stage.desktop()),
            story: self.story.clone(),
        })
    }

    fn open(&self) -> Vec<String> {
        let drawing = self.stage.drawing();
        drawing.open.into_iter().map(|name| name.page).collect()
    }

    /// What the pages of the five applications are told.
    #[must_use]
    pub fn around(&self) -> Around {
        Around {
            story: self.story.clone(),
            open: self.open(),
        }
    }

    /// What the page of the todos at `address` is told.
    #[must_use]
    pub fn around_todo(&self, address: &str) -> prosopon_todos::Around {
        let open = self.open();
        let open = open.iter().filter_map(|a| match Screen::parse(a)? {
            Screen::Todos(page) => Some(page),
            Screen::Inbox(_)
            | Screen::Mail(_)
            | Screen::Calendar(_)
            | Screen::Secretary(_)
            | Screen::Settings(_) => None,
        });
        let mentions = match Screen::parse(address) {
            Some(Screen::Todos(TodoPage::Todo(n))) => {
                let letter = (0..).zip(&LETTERS).find(|(_, l)| l.todo == Some(n));
                let from = letter.and_then(|(k, _)| {
                    self.story
                        .mention(About::Letter(k), "The mail it came from")
                });
                let talk = self.story.talked(About::Todo(n));
                from.into_iter().chain(talk).collect()
            }
            _ => Vec::new(),
        };
        prosopon_todos::Around {
            todos: self.story.todos.clone(),
            mentions,
            open: open.collect(),
        }
    }

    /// What the page at `address` is called over its window.
    #[must_use]
    pub fn name(&self, address: &str) -> String {
        let story = &self.story;
        let gone = || "Not there".to_owned();
        match Screen::parse(address) {
            None => gone(),
            Some(Screen::Todos(TodoPage::List)) => "Todos".into(),
            Some(Screen::Todos(TodoPage::Todo(n))) => story.named(About::Todo(n)),
            Some(Screen::Inbox(Inbox::List)) => "Inbox".into(),
            Some(Screen::Inbox(Inbox::Card(n))) => story.named(About::Card(n)),
            Some(Screen::Mail(Mail::List)) => "Mail".into(),
            Some(Screen::Mail(Mail::Letter(n))) => story.named(About::Letter(n)),
            Some(Screen::Calendar(Calendar::Days)) => "Calendar".into(),
            Some(Screen::Calendar(Calendar::Day(d))) => DAYS
                .get(usize::from(d))
                .map_or_else(gone, |day| day.0.into()),
            Some(Screen::Calendar(Calendar::Event(d, e))) => {
                event_of(d, e).map_or_else(gone, |(_, event)| event.what.into())
            }
            Some(Screen::Secretary(Secretary::List)) => "Secretary".into(),
            Some(Screen::Secretary(Secretary::Brief)) => "This morning".into(),
            Some(Screen::Secretary(Secretary::Part(n))) => {
                BRIEF.get(usize::from(n)).map_or_else(gone, |p| p.0.into())
            }
            Some(Screen::Secretary(Secretary::Talk(about))) => {
                format!("About: {}", story.named(about))
            }
            Some(Screen::Settings(Settings::List)) => "Settings".into(),
            Some(Screen::Settings(Settings::One(n))) => SETTINGS
                .get(usize::from(n))
                .map_or_else(gone, |s| s.0.into()),
        }
    }

    /// What the bar is told.
    #[must_use]
    pub fn beside(&self) -> Beside {
        let drawing = self.stage.drawing();
        let places = applications().map(|(name, root)| {
            let its = |page: &str| Screen::parse(page).is_some_and(|p| application(&p) == root);
            let stands: Vec<At> = drawing
                .open
                .iter()
                .filter(|n| its(&n.page))
                .map(|n| n.at)
                .collect();
            let at = if stands.contains(&At::Focus) {
                Stands::Focused
            } else if stands.contains(&At::Drawn) {
                Stands::Shown
            } else {
                Stands::Away
            };
            Place {
                name: name.into(),
                address: root.print(),
                at,
            }
        });
        Beside {
            places: places.into(),
            acts: self.acts(),
        }
    }

    /// What the page in focus can be asked about.
    fn about(&self) -> Option<About> {
        match self.stage.desktop().focused() {
            Screen::Todos(TodoPage::Todo(n)) => Some(About::Todo(*n)),
            Screen::Mail(Mail::Letter(n)) => Some(About::Letter(*n)),
            Screen::Calendar(Calendar::Event(d, e)) => Some(About::Event(*d, *e)),
            Screen::Inbox(Inbox::Card(n)) => Some(About::Card(*n)),
            Screen::Todos(TodoPage::List)
            | Screen::Inbox(Inbox::List)
            | Screen::Mail(Mail::List)
            | Screen::Calendar(Calendar::Days | Calendar::Day(_))
            | Screen::Secretary(_)
            | Screen::Settings(_) => None,
        }
    }

    fn acts(&self) -> Vec<Act> {
        let focus = self.stage.desktop().focused();
        let about = self.about();
        let done = match about {
            Some(About::Todo(n)) => self.story.todos.get(usize::from(n)).map(|todo| Act::Done {
                todo: n,
                done: todo.done,
            }),
            Some(About::Letter(_) | About::Event(..) | About::Card(_)) | None => None,
        };
        let ask = about.map(|_| Act::Ask);
        // Taking apart moves the desktop only where the page is below the one its window begins at.
        let out = (focus.home() != *focus
            && self.stage.clone().pressed(&take_out(focus)).is_some())
        .then_some(Act::TakeOut);
        done.into_iter().chain(ask).chain(out).collect()
    }

    /// The press on "Ask": from the page in focus to its talk, as a mention leads.
    pub fn ask(&mut self) -> Option<Step> {
        let from = self.stage.desktop().focused().print();
        let to = named(&Secretary::Talk(self.about()?));
        self.stage.pressed(&Press::Go { from, to })
    }

    /// The press on "Take out": the page in focus takes a window of its own.
    pub fn take_out(&mut self) -> Option<Step> {
        let focus = self.stage.desktop().focused().clone();
        self.stage.pressed(&take_out(&focus))
    }

    /// What the page of a talk asks. Answers the addresses of the pages it changed.
    pub fn asked(&mut self, asked: &Asked) -> Vec<String> {
        match asked {
            &Asked::Wish { about, wish } => {
                let changed = self.story.wished(about, wish);
                changed
                    .into_iter()
                    .map(|n| Screen::from(TodoPage::Todo(n)).print())
                    .collect()
            }
            Asked::Say { about, words } => {
                self.story.said(*about, words);
                Vec::new()
            }
        }
    }

    /// "Done" or "Not done" on the bar.
    pub fn done(&mut self, todo: u8) {
        if let Some(todo) = self.story.todos.get_mut(usize::from(todo)) {
            todo.done = !todo.done;
        }
    }
}

fn take_out(page: &Screen) -> Press {
    Press::TakeOut { page: page.print() }
}
