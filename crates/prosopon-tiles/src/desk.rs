//! The desktop with the story on it, and what the bar and each page are told.

use components::{Application, Can, Count, Listed, Offers, Panel, Verb, offers};
use prosopon_todos::{Page as TodoPage, RULES};
use serde::{Deserialize, Serialize};
use tiles::{Address, Saved, named};
use tileshost::{Desk as _, Offered, Press, Stage, Step};
use viewtree::Stroke;

use crate::apps::{
    calendar::Calendar, inbox::Inbox, mail::Mail, secretary::Secretary, settings::Settings,
};
use crate::screen::Screen;
use crate::story::{About, BRIEF, CARDS, DAYS, LETTERS, SETTINGS, Story, event_of};
use crate::views::{Around, Asked};

const DONE: Verb = Verb::new("Done", &[Stroke::Char('d')]);
const NOT_DONE: Verb = Verb::new("Not done", &[Stroke::Char('d')]);
const ASK: Verb = Verb::new("Ask", &[Stroke::Char('a')]);

/// What the application can do with the page in focus.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, prodrome_json::FromJson)]
pub enum Act {
    /// Done, or not done where it is already.
    Done { todo: u8, done: bool },
    /// The talk about it, which is a mention: a window that begins at the talk.
    Ask,
}

impl Offered for Act {
    fn offer<M: Clone + 'static>(&self, does: M) -> Offers<M> {
        match self {
            Act::Done { done: false, .. } => offers![DONE => Can::now(does)],
            Act::Done { done: true, .. } => offers![NOT_DONE => Can::now(does)],
            Act::Ask => offers![ASK => Can::now(does)],
        }
    }
}

/// What a page is told: the todos' pages what their application reads, the others the story.
#[derive(Serialize)]
#[serde(untagged)]
pub enum Told {
    Todos(prosopon_todos::Around),
    Others(Around),
}

/// The applications, in the order of the bar.
fn roots() -> [(&'static str, Screen); 6] {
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

impl tileshost::Desk for Desk {
    type Page = Screen;
    type Told = Told;
    type Act = Act;
    type Posted = Asked;

    /// The todos' list alone and the story as it begins where the device kept none that can be read.
    fn open(kept: Option<&str>, _: &str) -> Desk {
        let kept = kept.and_then(|kept| serde_json::from_str::<Kept>(kept).ok());
        let (desktop, story) = match kept {
            Some(Kept { desktop, story }) => (Some(desktop), story),
            None => (None, Story::default()),
        };
        Desk {
            stage: Stage::restored(desktop, &Screen::from(TodoPage::List), RULES),
            story,
        }
    }

    fn stage(&self) -> &Stage<Screen> {
        &self.stage
    }

    fn stage_mut(&mut self) -> &mut Stage<Screen> {
        &mut self.stage
    }

    fn name(&self, page: &Screen) -> String {
        let story = &self.story;
        let gone = || "Not there".to_owned();
        match *page {
            Screen::Todos(page) => prosopon_todos::name(&story.todos, page),
            Screen::Inbox(Inbox::List) => "Inbox".into(),
            Screen::Inbox(Inbox::Card(n)) => story.named(About::Card(n)),
            Screen::Mail(Mail::List) => "Mail".into(),
            Screen::Mail(Mail::Letter(n)) => story.named(About::Letter(n)),
            Screen::Calendar(Calendar::Days) => "Calendar".into(),
            Screen::Calendar(Calendar::Day(d)) => DAYS
                .get(usize::from(d))
                .map_or_else(gone, |day| day.0.into()),
            Screen::Calendar(Calendar::Event(d, e)) => {
                event_of(d, e).map_or_else(gone, |(_, event)| event.what.into())
            }
            Screen::Secretary(Secretary::List) => "Secretary".into(),
            Screen::Secretary(Secretary::Brief) => "This morning".into(),
            Screen::Secretary(Secretary::Part(n)) => {
                BRIEF.get(usize::from(n)).map_or_else(gone, |p| p.0.into())
            }
            Screen::Secretary(Secretary::Talk(about)) => {
                format!("About: {}", story.named(about))
            }
            Screen::Settings(Settings::List) => "Settings".into(),
            Screen::Settings(Settings::One(n)) => SETTINGS
                .get(usize::from(n))
                .map_or_else(gone, |s| s.0.into()),
        }
    }

    fn told(&self, page: &Screen) -> Told {
        match *page {
            Screen::Todos(page) => Told::Todos(self.around_todo(page)),
            Screen::Inbox(_)
            | Screen::Mail(_)
            | Screen::Calendar(_)
            | Screen::Secretary(_)
            | Screen::Settings(_) => Told::Others(self.around()),
        }
    }

    /// "Done" or "Not done", or the press on "Ask": from the page in focus to its talk, as a mention leads.
    fn does(&mut self, act: Act) -> Option<Step> {
        match act {
            Act::Done { todo, .. } => {
                if let Some(todo) = self.story.todos.get_mut(usize::from(todo)) {
                    todo.done = !todo.done;
                }
                None
            }
            Act::Ask => {
                let from = self.stage.desktop().focused().print();
                let to = named(&Secretary::Talk(self.about()?));
                self.stage.pressed(&Press::Go { from, to })
            }
        }
    }

    /// What the page of a talk asks.
    fn posted(&mut self, asked: Asked) {
        match asked {
            Asked::Wish { about, wish } => self.story.wished(about, wish),
            Asked::Say { about, words } => self.story.said(about, &words),
        }
    }

    fn kept(&self) -> Option<String> {
        serde_json::to_string(&Kept {
            desktop: self.stage.saved(),
            story: self.story.clone(),
        })
        .ok()
    }

    fn things(&self, list: &Screen) -> Vec<Screen> {
        let story = &self.story;
        match list {
            Screen::Todos(TodoPage::List) => (0..)
                .take(story.todos.len())
                .map(|n| TodoPage::Todo(n).into())
                .collect(),
            Screen::Inbox(Inbox::List) => (0..)
                .take(CARDS.len())
                .map(|n| Inbox::Card(n).into())
                .collect(),
            Screen::Mail(Mail::List) => (0..)
                .take(LETTERS.len())
                .map(|n| Mail::Letter(n).into())
                .collect(),
            Screen::Calendar(Calendar::Days) => (0..)
                .take(DAYS.len())
                .map(|d| Calendar::Day(d).into())
                .collect(),
            Screen::Secretary(Secretary::List) => std::iter::once(Secretary::Brief.into())
                .chain(story.talks.iter().map(|t| Secretary::Talk(t.about).into()))
                .collect(),
            Screen::Secretary(Secretary::Brief) => (0..)
                .take(BRIEF.len())
                .map(|n| Secretary::Part(n).into())
                .collect(),
            Screen::Settings(Settings::List) => (0..)
                .take(SETTINGS.len())
                .map(|n| Settings::One(n).into())
                .collect(),
            Screen::Todos(TodoPage::Todo(_))
            | Screen::Inbox(Inbox::Card(_))
            | Screen::Mail(Mail::Letter(_))
            | Screen::Calendar(Calendar::Day(_) | Calendar::Event(..))
            | Screen::Secretary(Secretary::Part(_) | Secretary::Talk(_))
            | Screen::Settings(Settings::One(_)) => Vec::new(),
        }
    }

    fn acts(&self) -> Vec<Act> {
        let about = self.about();
        let done = match about {
            Some(About::Todo(n)) => self.story.todos.get(usize::from(n)).map(|todo| Act::Done {
                todo: n,
                done: todo.done,
            }),
            Some(About::Letter(_) | About::Event(..) | About::Card(_)) | None => None,
        };
        done.into_iter().chain(about.map(|_| Act::Ask)).collect()
    }

    fn applications(&self) -> Vec<Application> {
        let applications = roots().into_iter().map(|(name, root)| Application {
            name: name.into(),
            href: href(&root.print()),
            panel: self.panel(&root),
        });
        applications.collect()
    }
}

impl Desk {
    fn open_pages(&self) -> Vec<String> {
        let drawing = self.stage.drawing();
        drawing.open.into_iter().map(|name| name.page).collect()
    }

    /// What the pages of the five applications are told.
    fn around(&self) -> Around {
        Around {
            story: self.story.clone(),
            open: self.open_pages(),
        }
    }

    /// What the page of the todo or list `page` of the todos is told.
    fn around_todo(&self, page: prosopon_todos::Page) -> prosopon_todos::Around {
        let open = self.open_pages();
        let open = open.iter().filter_map(|a| match Screen::parse(a)? {
            Screen::Todos(TodoPage::Todo(n)) => Some(n),
            Screen::Todos(TodoPage::List)
            | Screen::Inbox(_)
            | Screen::Mail(_)
            | Screen::Calendar(_)
            | Screen::Secretary(_)
            | Screen::Settings(_) => None,
        });
        let mentions = match page {
            TodoPage::Todo(n) => {
                let letter = (0..).zip(&LETTERS).find(|(_, l)| l.todo == Some(n));
                let from = letter.and_then(|(k, _)| {
                    self.story
                        .mention(About::Letter(k), "The mail it came from")
                });
                let talk = self.story.talked(About::Todo(n));
                from.into_iter().chain(talk).collect()
            }
            TodoPage::List => Vec::new(),
        };
        prosopon_todos::Around {
            todos: self.story.todos.clone(),
            mentions,
            open: open.collect(),
        }
    }

    fn listed(&self, address: &str) -> Listed {
        Listed {
            name: self.called(address),
            href: href(address),
        }
    }

    /// The few things of the application whose page is `root`, and how many there are.
    fn panel(&self, root: &Screen) -> Panel {
        if let Screen::Settings(_) = root {
            return Panel::None;
        }
        let things = self.things(root);
        let count = things.len();
        // Of the todos, the few are those still to do.
        let undone = |page: &Screen| match page {
            Screen::Todos(TodoPage::Todo(n)) => {
                let todo = self.story.todos.get(usize::from(*n));
                todo.is_some_and(|todo| !todo.done)
            }
            Screen::Todos(TodoPage::List)
            | Screen::Inbox(_)
            | Screen::Mail(_)
            | Screen::Calendar(_)
            | Screen::Secretary(_)
            | Screen::Settings(_) => true,
        };
        Panel::Things {
            count: Count {
                shown: count.to_string(),
                said: format!("{count} in all"),
            },
            things: things
                .into_iter()
                .filter(undone)
                .take(2)
                .map(|page| self.listed(&page.print()))
                .collect(),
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
}

fn href(address: &str) -> String {
    format!("#{address}")
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use proptest::prelude::*;
    use viewtree::{Attr, Program};

    use tiles::application;
    use tileshost::{Bar, Beside};

    use super::*;

    const PAGES: [&str; 8] = [
        "/todos/",
        "/todos/0",
        "/todos/5",
        "/mail/0",
        "/mail/6",
        "/calendar/d/1",
        "/secretary/b",
        "/settings/",
    ];

    /// The links of the bar and Home that have a dot, and all their links.
    fn links(desk: &Desk) -> (BTreeSet<String>, BTreeSet<String>) {
        let (mut marked, mut all) = (BTreeSet::new(), BTreeSet::new());
        Bar::view(&Bar::init(Beside::of(desk)).0).elements(&mut |_, e| {
            if let Some((_, href)) = e.attrs.iter().find(|(a, _)| *a == Attr::Href) {
                all.insert(href.clone());
                if e.attrs.iter().any(|(a, _)| *a == Attr::Data("open")) {
                    marked.insert(href.clone());
                }
            }
        });
        (marked, all)
    }

    proptest! {
        #[test]
        fn home_marks_the_pages_on_the_desktop_and_their_applications(
            presses in proptest::collection::vec((0..4u8, 0..PAGES.len()), 0..12),
            wide in proptest::bool::ANY,
        ) {
            let mut desk = Desk::open(None, "");
            let (w, h) = if wide { (1200, 800) } else { (400, 800) };
            let stands = if wide { tileshost::HomeStands::Beside } else { tileshost::HomeStands::Over };
            desk.stage.room(tiles::Size { w: tiles::Px(w), h: tiles::Px(h) }, stands);
            for (press, page) in presses {
                let page = PAGES[page].to_owned();
                desk.stage.pressed(&match press {
                    0 | 1 => Press::Open { page },
                    2 => Press::Close { page },
                    _ => Press::TakeOut { page },
                });
            }
            let open: BTreeSet<String> = desk
                .stage
                .drawing()
                .open
                .iter()
                .flat_map(|name| {
                    let page = Screen::parse(&name.page).expect("the drawing prints its pages");
                    [format!("#{}", name.page), format!("#{}", application(&page).print())]
                })
                .collect();
            let (marked, all) = links(&desk);
            prop_assert!(open.is_subset(&all), "{open:?} {all:?}");
            prop_assert_eq!(marked, open);
        }
    }
}
