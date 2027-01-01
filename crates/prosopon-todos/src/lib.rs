//! Todos: a list of them, and each one a page. It depends on no other application: what a todo mentions of another is data
//! it is given ([`Mention`]), and alone on a desktop it is given none.
#![forbid(unsafe_code)]

use components::{Back, Go, Telling, button, column, item, page, rows, sentence};
use prodrome_json::FromJson;
use serde::{Deserialize, Serialize};
use tiles::{Address, Application, Home, Page as Tile, Px, Shape, Share};
use tileshost::Dressed;
use ts_rs::TS;
use viewtree::gap::Mark;
use viewtree::host::Hosted;
use viewtree::node::Never;
use viewtree::{Node, Program};

/// The program asks for nothing, so these are never made.
type Asks = prosopon::Never;

/// A page of the todos.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, FromJson)]
#[serde(try_from = "String", into = "String")]
pub enum Page {
    List,
    Todo(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    List,
    Todo,
}

impl Tile for Page {
    type Kind = Kind;

    fn kind(&self) -> Kind {
        match self {
            Page::List => Kind::List,
            Page::Todo(_) => Kind::Todo,
        }
    }

    fn shape(&self) -> Shape {
        Shape::Flows {
            least: Px(match self {
                Page::List => 280,
                Page::Todo(_) => 360,
            }),
        }
    }

    fn share(&self) -> Share {
        match self {
            Page::List => Share::ONE,
            Page::Todo(_) => Share::TWO,
        }
    }
}

impl Home for Page {
    fn home(&self) -> Page {
        Page::List
    }
}

impl Address for Page {
    fn print(&self) -> String {
        match self {
            Page::List => "/".into(),
            Page::Todo(n) => format!("/{n}"),
        }
    }

    fn parse(s: &str) -> Option<Page> {
        let n = s.strip_prefix('/')?;
        if n.is_empty() {
            return Some(Page::List);
        }
        n.parse()
            .ok()
            .map(Page::Todo)
            .filter(|page| page.print() == s)
    }
}

impl Application for Page {
    const NAME: &'static str = "todos";
}

impl TryFrom<String> for Page {
    type Error = String;

    fn try_from(address: String) -> Result<Page, String> {
        Page::parse(&address).ok_or(address)
    }
}

impl From<Page> for String {
    fn from(page: Page) -> String {
        page.print()
    }
}

/// What a page hands its host beside its address: nothing, since what it is called is in [`Todo`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
pub struct Leaf {}

impl Dressed for Page {
    type Leaf = Leaf;

    fn leaf(&self) -> Leaf {
        Leaf {}
    }
}

/// One thing to do.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, FromJson)]
pub struct Todo {
    pub title: String,
    /// When it is due, in words.
    pub when: String,
    /// Its paragraphs.
    pub words: Vec<String>,
    pub done: bool,
}

impl Todo {
    #[must_use]
    pub fn new(title: &str, when: &str, words: &str) -> Todo {
        Todo {
            title: title.into(),
            when: when.into(),
            words: words.split('\n').map(Into::into).collect(),
            done: false,
        }
    }

    /// The line under its title in a list.
    #[must_use]
    pub fn said(&self) -> String {
        if self.done {
            format!("Done · {}", self.when)
        } else {
            self.when.clone()
        }
    }
}

/// The todos a device has before a person changes any.
#[must_use]
pub fn seed() -> Vec<Todo> {
    [
        (
            "Book the ferry to the island",
            "Friday",
            "The morning boat fills up first. The harbour office wrote with the winter times.",
        ),
        (
            "Return the borrowed telescope",
            "Saturday",
            "It goes back in its case, with the small eyepiece.",
        ),
        (
            "Choose a colour for the shed door",
            "No date",
            "Green matches the gate. Blue matches the sky about twice a year.",
        ),
        (
            "Send the choir the new song list",
            "Monday",
            "Eleven songs, two of them short.",
        ),
        (
            "Repair the garden lamp",
            "Next week",
            "The bulb is fine. It is the switch.",
        ),
        (
            "Ask about the atlas of tides",
            "Next week",
            "They hold it for a week.",
        ),
        (
            "Clean the kettle",
            "No date",
            "Vinegar, then twice with water.",
        ),
    ]
    .map(|(title, when, words)| Todo::new(title, when, words))
    .into()
}

/// What is said of a link to a page of another application: the words on it, and what is behind it, so that a person need
/// not open it to know.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, FromJson)]
pub struct Mention {
    /// The `href`, as `tileshost::mention` writes it.
    pub href: String,
    pub words: String,
    pub behind: String,
}

impl Mention {
    /// A button that leads there, over the line that says what is behind it.
    #[must_use]
    pub fn drawn<M: Clone + 'static>(&self) -> Node<M> {
        column([
            (
                "to",
                button(format!("{} ↗", self.words), Go::Link(self.href.clone())),
            ),
            ("behind", sentence(Telling::Read, self.behind.clone())),
        ])
    }
}

/// What the desktop says to each page of the todos.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, FromJson)]
pub struct Around {
    pub todos: Vec<Todo>,
    /// What this page mentions.
    pub mentions: Vec<Mention>,
    /// The pages of the todos that are open, which the list marks.
    pub open: Vec<Page>,
}

/// The program of one page.
pub struct Todos;

#[derive(Debug, Clone)]
pub struct Model {
    page: Page,
    around: Around,
}

impl Program for Todos {
    type Model = Model;
    type Msg = Around;
    type Effect = prosopon::Effect<Asks, Asks, Asks>;
    type Flags = Page;
    type Slot = Never;
    type Sub = Never;

    fn init(page: Page) -> (Model, Vec<Self::Effect>) {
        let around = Around {
            todos: Vec::new(),
            mentions: Vec::new(),
            open: Vec::new(),
        };
        (Model { page, around }, Vec::new())
    }

    fn update(model: &mut Model, around: Around) -> Vec<Self::Effect> {
        model.around = around;
        Vec::new()
    }

    fn view(model: &Model) -> Node<Around> {
        view(model.page, &model.around)
    }
}

fn view<M: Clone + 'static>(at: Page, around: &Around) -> Node<M> {
    match at {
        Page::List => {
            let list = around.todos.iter().zip(0..).map(|(todo, n): (&Todo, u8)| {
                let opens = Go::Link(format!("#{}", Page::Todo(n).print()));
                let row = item(components::Title::new(todo.title.clone()).facts([todo.said()]));
                let row = if around.open.contains(&Page::Todo(n)) {
                    row.current(opens)
                } else {
                    row.opens(opens)
                };
                (n.to_string(), row.draw(Mark::Quiet))
            });
            page("Todos", Back::Nowhere, rows(list))
        }
        Page::Todo(n) => {
            let Some(todo) = around.todos.get(usize::from(n)) else {
                return page(
                    "Todos",
                    Back::Nowhere,
                    sentence(Telling::Read, "This todo is not there.".to_owned()),
                );
            };
            let paragraphs =
                todo.words.iter().enumerate().map(|(i, words)| {
                    (format!("words-{i}"), sentence(Telling::Read, words.clone()))
                });
            let mentions = around
                .mentions
                .iter()
                .enumerate()
                .map(|(i, m)| (format!("mention-{i}"), m.drawn()));
            let body = std::iter::once(("when".to_owned(), sentence(Telling::Read, todo.said())))
                .chain(paragraphs)
                .chain(mentions);
            page(todo.title.clone(), Back::Nowhere, column(body))
        }
    }
}

/// The program's boundary: it is told what is around it, and asks for nothing.
pub type Told = prosopon::Input<Around, Asks, Asks, Asks, viewtree::Beside>;

impl Hosted for Todos {
    type Told = prosopon::Effect<viewtree::asks::Handle, Asks, Asks>;

    fn told(effect: Self::Effect, _: impl FnMut(Never) -> viewtree::asks::Handle) -> Self::Told {
        prosopon::told(
            effect,
            |slot: prosopon::Slot<Asks, Asks, Asks>| match slot {
                prosopon::Slot::Held(ask)
                | prosopon::Slot::Asked(ask)
                | prosopon::Slot::Streamed(ask) => match ask {},
            },
        )
    }

    type Input = Told;
    fn input(
        input: Told,
        _: impl FnOnce(viewtree::asks::Handle) -> Option<Never>,
    ) -> Option<Around> {
        match input {
            prosopon::Input::Context(around) => Some(around),
            // A tile's program keeps no place in the address: the desktop does.
            prosopon::Input::Moved { .. } => None,
            prosopon::Input::Answered { ask, .. }
            | prosopon::Input::Kept { ask, .. }
            | prosopon::Input::Held { ask, .. }
            | prosopon::Input::Changed { ask, .. }
            | prosopon::Input::Heard { ask, .. }
            | prosopon::Input::Opened { ask }
            | prosopon::Input::Lost { ask } => match ask {},
        }
    }

    type Reply = Never;
    fn reply(
        reply: Never,
        _: Vec<u8>,
        _: impl FnOnce(viewtree::asks::Handle) -> Option<Never>,
    ) -> Option<Around> {
        match reply {}
    }
}
