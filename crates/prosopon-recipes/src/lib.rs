#![forbid(unsafe_code)]

//! A box of recipes that the people who share it keep together.

mod book;
mod lifted;
pub mod office;
mod recipe;
mod seeds;

use std::collections::{BTreeMap, BTreeSet};

use components::stack::Named as _;
use components::{
    Action, Actions, Answered, Back, Body, Chosen, Disclosure, Edge, Empty, Field, Fold, Go, Heard,
    Inset, Keyed, Matter, News, Opener, Said, Sheet, Shell, Tick, Tone, Topline, Typed,
    action_sheet, button, checkbox, chips, choice, column, entry, field, halves, item, label, list,
    numbered, row, rows, section,
};
use prodrome::schema::headed::Constructors;
use prodrome_json::FromJson;
use prosopon::never::Never;
use prosopon::{Device, Keeping, Reply, ToastKind};
use prosopon_store::proof::{Session, Writer};
use prosopon_store::run::Run;
use prosopon_store::server::{Server, Stored};
use prosopon_store::shelf::Shelf;
use serde::Serialize;
use viewtree::Handle;
use viewtree::gap::{Mark, Unkept};
use viewtree::optic::{Each, Only};
use viewtree::page::{HostedPage, Page, Writes};
use viewtree::replica::{Computes, Network};
use viewtree::state::{Known, Set, Shared, Update};
use viewtree::{Beside, Node, Parts, view};

use crate::book::{Book, Change, Entry};
use crate::lifted::Lifted;
use crate::recipe::{Course, Draft, Line, Named, Recipe, Tag};

/// What lies over an open recipe.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Over {
    #[default]
    Nothing,
    Menu,
    Confirm,
    Editing(Draft),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Screen {
    #[default]
    Box,
    /// How the device keeps the box.
    Keeping,
    /// Whether to forget it.
    Forgetting,
    /// The form of the recipe that is to have this id.
    Adding(String, Draft),
    Recipe(String, Over),
}

/// The last thing this opening did to a recipe, with its form at that time, for a write that is refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Last {
    Saved(Draft),
    Removed(Draft),
}

/// Whether the person has read that a change was refused. The panel lists it until it is kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    Unread,
    Read,
}

/// The last thing this opening did to a recipe, and whether the person has read a refusal of it, if one comes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Write {
    pub what: Last,
    pub refusal: Refusal,
}

/// What this opening of the page wrote.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Wrote {
    /// No other opening has it, so the ids made here are new.
    pub opening: String,
    /// How many forms were saved.
    pub saved: u32,
    /// Each recipe that it wrote.
    pub last: BTreeMap<String, Write>,
}

impl Wrote {
    /// With `what` as the last change of the recipe `id`.
    fn with(&self, id: &str, what: Last) -> Self {
        let mut wrote = self.clone();
        let refusal = Refusal::Unread;
        wrote.last.insert(id.into(), Write { what, refusal });
        wrote
    }

    /// With the refusals of `ids` read.
    fn read(&self, ids: &BTreeSet<String>) -> Self {
        let mut wrote = self.clone();
        for (_, write) in wrote.last.iter_mut().filter(|(id, _)| ids.contains(*id)) {
            write.refusal = Refusal::Read;
        }
        wrote
    }

    /// Without the removal of the recipe `id`, when that was its last change.
    fn keeping(&self, id: &str) -> Self {
        let mut wrote = self.clone();
        wrote
            .last
            .retain(|of, write| of != id || matches!(write.what, Last::Saved(_)));
        wrote
    }

    /// An id for a new recipe, until a form is saved under it.
    fn id(&self) -> String {
        format!("{}-{}", self.opening, self.saved)
    }
}

#[derive(Parts)]
#[expect(
    dead_code,
    reason = "a struct of parts names them; it is never a value"
)]
#[store(Shelf<Book, Session, Server>)]
pub struct Recipes {
    #[place(shared = "book")]
    book: Book,
    #[place(view)]
    search: Set<String>,
    #[place(view)]
    lit: Set<BTreeSet<Tag>>,
    #[place(view)]
    screen: Set<Screen>,
    #[place(view)]
    wrote: Set<Wrote>,
    /// The panel under the bar, which lists what was not kept.
    #[place(view)]
    panel: Set<Fold>,
    #[place(view)]
    standing: Set<String>,
    /// How often the clock has ticked.
    #[place(view)]
    ticks: Set<u32>,
    #[place(device)]
    ticked: Set<BTreeMap<String, BTreeSet<String>>>,
}

#[derive(Clone, Debug)]
pub enum Act {
    Began {
        opening: String,
        standing: String,
    },
    Search(Heard),
    Light(Tag),
    Clear,
    /// Opens a page or a sheet, and shuts the panel.
    Show(Screen),
    Panel,
    Write(Draft),
    Save,
    Delete,
    /// The answer to "Delete this recipe?" that keeps it: a removal that was refused is no longer wanted.
    Keep,
    Share,
    Tick(String),
    Forget,
    Ticked,
    Forgot(Keeping),
}

/// What the page waits for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Ask {
    Clock,
    Forget,
}

viewtree::kinded!(Ask: Clock, Forget);

/// What stands over the form of a recipe that is in the box.
const EDIT: &str = "Edit the recipe";

/// How long the clock waits between two ticks (ms).
const TICK: u32 = 2000;

fn clock() -> Effect {
    Effect::Timer {
        ask: Ask::Clock,
        after: TICK,
    }
}

/// What a tab starts from.
#[derive(Clone, Debug, Serialize, FromJson)]
pub struct Flags {
    /// Who writes.
    pub actor: String,
    /// The name of this opening of the page.
    pub run: Run,
    /// When it opened, in ms since 1970.
    pub epoch: u64,
    /// What the person is told of how the device keeps the box.
    pub standing: String,
    /// What the box holds as it opened.
    pub store: Stored,
    /// What the device kept of the box.
    pub device: Device,
}

type Effect = prosopon::Effect<Ask, (), Never>;

impl Page for Recipes {
    type State = Recipes;
    type Act = Act;
    type Effect = Effect;
    type Flags = Flags;

    fn init(flags: Flags) -> (Vec<Act>, Vec<Effect>) {
        let Flags { run, standing, .. } = flags;
        let opening = run.into();
        (vec![Act::Began { opening, standing }], vec![clock()])
    }

    fn act(known: &Known<Recipes>, act: Act) -> (Update<Recipes>, Vec<Effect>) {
        let screen = &known.screen.value;
        let open = match screen {
            Screen::Recipe(id, _) => known.book.value.get(id).map(|recipe| (id, recipe)),
            Screen::Box | Screen::Keeping | Screen::Forgetting | Screen::Adding(..) => None,
        };
        let mut effects = Vec::new();
        let update = match act {
            Act::Began { opening, standing } => {
                let wrote = Wrote {
                    opening,
                    ..Wrote::default()
                };
                Recipes::wrote(wrote).then(Recipes::standing(standing))
            }
            Act::Search(Heard::Typed(Typed(words))) => Recipes::search(words),
            Act::Search(Heard::Enter | Heard::Escape) => Update::none(),
            Act::Light(tag) => Recipes::lit(&known.lit.value ^ &BTreeSet::from([tag])),
            Act::Clear => Recipes::search(String::new()).then(Recipes::lit(BTreeSet::new())),
            Act::Show(screen) => Recipes::screen(screen).then(shut(known)),
            Act::Panel => match known.panel.value {
                Fold::Shut => Recipes::panel(Fold::Open),
                Fold::Open => shut(known),
            },
            Act::Write(draft) => Recipes::screen(match screen {
                Screen::Adding(id, _) => Screen::Adding(id.clone(), draft),
                Screen::Recipe(id, _) => Screen::Recipe(id.clone(), Over::Editing(draft)),
                Screen::Box | Screen::Keeping | Screen::Forgetting => screen.clone(),
            }),
            Act::Save => {
                let written = match screen {
                    Screen::Adding(id, draft) => Some((id, draft, Screen::Box)),
                    Screen::Recipe(id, Over::Editing(draft)) => {
                        Some((id, draft, Screen::Recipe(id.clone(), Over::Nothing)))
                    }
                    Screen::Box | Screen::Keeping | Screen::Forgetting | Screen::Recipe(..) => None,
                };
                let saved = written.and_then(|(id, draft, next)| {
                    let change = Change {
                        id: id.clone(),
                        entry: Entry::Put(draft.recipe().ok()?),
                    };
                    let mut wrote = known.wrote.value.with(id, Last::Saved(draft.clone()));
                    wrote.saved += 1;
                    let next = Recipes::wrote(wrote).then(Recipes::screen(next));
                    Some(Recipes::book(change).then(next))
                });
                saved.unwrap_or_else(Update::none)
            }
            Act::Delete => open.map_or_else(Update::none, |(id, recipe)| {
                let removal = Change {
                    id: id.clone(),
                    entry: Entry::Remove,
                };
                let removed = Book::with_inverse(&known.book.value, removal);
                let last = Last::Removed(Draft::of(recipe));
                let wrote = known.wrote.value.with(id, last);
                Update::undoable::<RecipesBook>("Removed.", removed)
                    .then(Recipes::wrote(wrote))
                    .then(Recipes::screen(Screen::Box))
            }),
            Act::Keep => open.map_or_else(Update::none, |(id, _)| {
                Recipes::wrote(known.wrote.value.keeping(id))
                    .then(Recipes::screen(Screen::Recipe(id.clone(), Over::Nothing)))
            }),
            Act::Share => open.map_or_else(Update::none, |(id, recipe)| {
                effects.push(Effect::Copy {
                    text: recipe.text(),
                });
                Recipes::screen(Screen::Recipe(id.clone(), Over::Nothing))
            }),
            Act::Tick(ingredient) => open.map_or_else(Update::none, |(id, _)| {
                let mut ticked = known.ticked.value.clone();
                let of = ticked.entry(id.clone()).or_default();
                *of = &*of ^ &BTreeSet::from([ingredient]);
                Recipes::ticked(ticked)
            }),
            Act::Forget => {
                effects.push(Effect::Forget { ask: Ask::Forget });
                Recipes::screen(Screen::Box)
            }
            Act::Forgot(keeping) => {
                effects.extend(unforgotten(keeping).map(|words| Effect::Toast {
                    words: words.into(),
                    kind: ToastKind::Error,
                }));
                Update::none()
            }
            Act::Ticked => {
                effects.push(clock());
                Recipes::ticks(known.ticks.value.saturating_add(1))
            }
        };
        (update, effects)
    }

    fn view(known: &Known<Recipes>) -> Node<Act> {
        let (of, shell, lying) = match &known.screen.value {
            Screen::Box | Screen::Keeping => (None, shelf(known), None),
            Screen::Forgetting => (None, shelf(known), forgetting()),
            Screen::Adding(_, draft) => {
                (None, shelf(known), form("Add a recipe", draft, Screen::Box))
            }
            Screen::Recipe(id, over) => match known.book.value.get(id) {
                Some(recipe) => (
                    Some(id),
                    one(known, id, recipe),
                    over_one(known, id, recipe, over),
                ),
                // Somebody else deleted it. What is being written stays, and Save puts the recipe back.
                None => match over {
                    Over::Editing(draft) => (None, shelf(known), form(EDIT, draft, Screen::Box)),
                    Over::Nothing | Over::Menu | Over::Confirm => (None, shelf(known), None),
                },
            },
        };
        let unkept = unkept(known);
        let line = Topline::new(
            Lifted::Panel.id(),
            news(&unkept, known.book.network),
            known.panel.value,
            Act::Panel,
        );
        let place = of.map_or_else(|| "box".to_owned(), |id| format!("recipe {id}"));
        let page = line.over(place, shell, || {
            if unkept.is_empty() {
                label("A change that is not kept is listed here.")
            } else {
                rows(unkept.into_iter().map(Lost::row)).into()
            }
        });
        view! { Div "" [ page, lying, ] }
    }
}

fn forgetting() -> Option<Node<Act>> {
    let forget = Action::new("Forget everything", Tone::Destructive, Act::Forget);
    Actions::new(forget, Vec::new()).ok().map(|actions| {
        action_sheet(
            &sheet("Forget everything on this device?", Lifted::Forgetting),
            &actions.asked(
                "The box goes back to the recipes it came with. This cannot be undone.",
                "Keep everything",
            ),
            Clone::clone,
            Act::Show(Screen::Box),
        )
    })
}

/// What the bar says of the changes that were refused, and of a box that cannot be reached.
fn news(unkept: &[Lost], network: Network) -> News {
    let count = unkept.len();
    let (longest, shorter) = match count {
        0 => match network {
            Network::Online => return News::Quiet("Nothing needs you".to_owned()),
            Network::Offline => {
                return News::Said {
                    matter: Matter::Nothing,
                    network,
                    longest: "Offline".to_owned(),
                    shorter: Vec::new(),
                    aside: None,
                };
            }
        },
        1 => ("1 change was not kept".to_owned(), "1 not kept".to_owned()),
        _ => (
            format!("{count} changes were not kept"),
            format!("{count} not kept"),
        ),
    };
    // No screen reader hears the stroke through the mark, so the longest form says it.
    let longest = match network {
        Network::Online => longest,
        Network::Offline => format!("{longest}, offline"),
    };
    News::Said {
        matter: Matter::Failed,
        network,
        longest,
        shorter: vec![shorter, count.to_string()],
        aside: aside(unkept),
    }
}

/// What comes by itself of the refusals that were not read.
fn aside(unkept: &[Lost]) -> Option<String> {
    let unread = unkept
        .iter()
        .filter(|unkept| unkept.write.refusal == Refusal::Unread)
        .collect::<Vec<_>>();
    let (first, more) = unread.split_first()?;
    let (form, done) = match &first.write.what {
        Last::Saved(form) => (form, "saved"),
        Last::Removed(form) => (form, "removed"),
    };
    let title = form.title.as_str();
    Some(match more.len() {
        0 => format!("{title} was not {done}. {}", first.words),
        more => format!("{title} and {more} more were not kept."),
    })
}

/// Shuts the panel where it is open. The person has then read the refusals in it.
fn shut(known: &Known<Recipes>) -> Update<Recipes> {
    match known.panel.value {
        Fold::Shut => Update::none(),
        Fold::Open => {
            let read = unkept(known).into_iter().map(|unkept| unkept.id.clone());
            let wrote = known.wrote.value.read(&read.collect());
            Recipes::panel(Fold::Shut).then(Recipes::wrote(wrote))
        }
    }
}

/// Why the box is still on the device. Once it is forgotten, every tab starts again.
fn unforgotten(keeping: Keeping) -> Option<&'static str> {
    match keeping {
        Keeping::Kept => None,
        Keeping::Unkept(Unkept::NoRoom) => Some("Not forgotten: this device has no room left."),
        Keeping::Unkept(Unkept::Barred) => {
            Some("Not forgotten: this browser does not let the page forget.")
        }
    }
}

/// A change that was refused and is still wanted.
struct Lost<'a> {
    id: &'a String,
    write: &'a Write,
    /// The store's words.
    words: &'a str,
    /// Where it is done again: a save opens its form as it was saved, and a removal asks again.
    screen: Screen,
}

impl Lost<'_> {
    fn row(self) -> (String, Node<Act>) {
        let (Last::Saved(form) | Last::Removed(form)) = &self.write.what;
        let row = item(form.title.as_str()).opens(Go::Act(Act::Show(self.screen)));
        let words = self.words;
        (self.id.clone(), row.draw(Mark::Refused { words }))
    }
}

/// The changes that were refused, in the order of their ids.
fn unkept(known: &Known<Recipes>) -> Vec<Lost<'_>> {
    let wrote = known.wrote.value.last.iter();
    let lost = wrote.filter_map(|(id, write)| {
        let words = match known.book.mark(id, Recipes::now(known)) {
            Mark::Refused { words } => words,
            Mark::Quiet | Mark::StillTrying => return None,
        };
        let screen = match (known.book.value.get(id), &write.what) {
            (None, Last::Saved(form)) => Screen::Adding(id.clone(), form.clone()),
            (Some(_), Last::Saved(form)) => Screen::Recipe(id.clone(), Over::Editing(form.clone())),
            (Some(_), Last::Removed(_)) => Screen::Recipe(id.clone(), Over::Confirm),
            // Somebody else removed it.
            (None, Last::Removed(_)) => return None,
        };
        Some(Lost {
            id,
            write,
            words,
            screen,
        })
    });
    lost.collect()
}

fn shelf(known: &Known<Recipes>) -> Shell<Act> {
    let (search, lit) = (&known.search.value, &known.lit.value);
    let shown = Only(Each::<Book>::new(), |_: &String, recipe: &Recipe| {
        recipe.matches(search, lit)
    });
    let filtered = !search.trim().is_empty() || !lit.is_empty();
    let asked: Vec<_> = lit.iter().map(|tag| tag.word()).collect();
    let empty = if filtered {
        let search = Line::of(search).map(|s| s.words().to_owned());
        let asked = asked.iter().copied().map(str::to_owned).chain(search);
        let words = format!(
            "Nothing matches {}",
            asked.collect::<Vec<_>>().join(" and ")
        );
        Empty::Press(words, "Clear".into(), Go::Act(Act::Clear))
    } else {
        "No recipes yet".into()
    };
    let cards = list(
        &shown,
        &known.book,
        Answered::of(&known.book),
        Recipes::now(known),
        "recipes",
        empty,
        &(),
        |_, recipe, mark, ()| item(recipe.head()).opens(Go::Act(())).draw(mark),
        |id| format!("recipe-{id}"),
        |id, ()| Act::Show(Screen::Recipe(id.clone(), Over::Nothing)),
    );
    let searching = Field::new(
        "search",
        "Search",
        Keyed::Search { most: None },
        search.as_str(),
    );
    let add = Go::Act(Act::Show(Screen::Adding(
        known.wrote.value.id(),
        Draft::blank(),
    )));
    let fold = Fold::of_open(matches!(
        known.screen.value,
        Screen::Keeping | Screen::Forgetting
    ));
    let flip = Act::Show(match fold {
        Fold::Shut => Screen::Keeping,
        Fold::Open => Screen::Box,
    });
    let more = Disclosure::new("More", fold, "device").drawn("", flip, || {
        let forget = item("Forget everything").opens(Go::Act(Act::Show(Screen::Forgetting)));
        vec![column([
            ("standing", label(known.standing.value.as_str())),
            ("forget", rows([("item", forget.draw(Mark::Quiet))]).into()),
        ])]
    });
    let seek = column([
        ("search", field(&searching, Act::Search)),
        ("tags", tag_chips(lit, Act::Light)),
    ]);
    let found = column([("cards", cards), ("more", more)]);
    let body = halves([("seek", seek), ("found", found)]);
    let body = Body::Acting(body, "Add".into(), Ok(add));
    Shell::new("Recipes", Back::Nowhere, body)
}

fn tag_chips<A: Clone + 'static>(lit: &BTreeSet<Tag>, press: impl Fn(Tag) -> A) -> Node<A> {
    let options = Tag::ALL.iter().map(|&tag| (tag, tag.word().into()));
    chips("Tags", lit, options, |&tag| Go::Act(press(tag)))
}

fn sheet(open: &str, over: Lifted) -> Sheet {
    let fold = Fold::Open;
    Sheet::new(
        over.id(),
        open,
        fold,
        over.id().0,
        Edge::Foot(Inset::NONE),
        Opener::Page,
    )
}

fn form(heading: &str, draft: &Draft, shut: Screen) -> Option<Node<Act>> {
    let write = |change: fn(&mut Draft, String)| {
        let draft = draft.clone();
        move |heard| match heard {
            Heard::Typed(Typed(words)) => {
                let mut next = draft.clone();
                change(&mut next, words);
                Act::Write(next)
            }
            Heard::Enter => Act::Save,
            Heard::Escape => Act::Write(draft.clone()),
        }
    };
    let title = Field::new(
        "title",
        "Title",
        Keyed::Line { most: None },
        draft.title.as_str(),
    );
    let time = Field::new(
        "time",
        "Time in minutes",
        Keyed::Digits { most: None },
        draft.time.as_str(),
    )
    .said(match draft.minutes() {
        Ok(_) => Said::Quiet,
        Err(why) => Said::Unfit(why.words().to_owned()),
    });
    let courses = choice(
        "Course",
        &Chosen::Required(draft.course),
        Course::ALL
            .iter()
            .map(|&course| (course, course.word().into())),
        |&course| {
            Go::Act(Act::Write(Draft {
                course,
                ..draft.clone()
            }))
        },
    );
    let tags = tag_chips(&draft.tags, |tag| {
        Act::Write(Draft {
            tags: &draft.tags ^ &BTreeSet::from([tag]),
            ..draft.clone()
        })
    });
    let lines: Vec<(String, Node<Act>)> = draft
        .ingredients
        .iter()
        .map(|(&n, words)| {
            let id = format!("ingredient-{n}");
            let line = Field::new(id, "Ingredient", Keyed::Line { most: None }, words.as_str());
            let typed = draft.clone();
            let mut without = draft.clone();
            without.ingredients.remove(&n);
            let typing = move |heard| match heard {
                Heard::Typed(Typed(words)) => {
                    let mut next = typed.clone();
                    next.ingredients.insert(n, words);
                    Act::Write(next)
                }
                Heard::Enter | Heard::Escape => Act::Write(typed.clone()),
            };
            (
                n.to_string(),
                entry(&line, typing, Go::Act(Act::Write(without))),
            )
        })
        .collect();
    let mut longer = draft.clone();
    longer.another_row();
    let save = match draft.recipe() {
        Ok(_) => Ok(Go::Act(Act::Save)),
        Err(why) => Err(why.words().to_owned()),
    };
    sheet(heading, Lifted::Form).drawn(Act::Show(shut), || {
        let add = button("Add ingredient", Go::Act(Act::Write(longer)));
        let title = field(&title, write(|draft, words| draft.title = words));
        let time = field(&time, write(|draft, words| draft.time = words));
        let lines = lines.into_iter().chain([("longer".to_owned(), add)]);
        let body = column([
            ("head", row([("title", title), ("time", time)])),
            ("course", section("Course", courses)),
            ("tags", section("Tags", tags)),
            ("ingredients", section("Ingredients", column(lines))),
        ]);
        Body::Acting(body, "Save".into(), save)
    })
}

#[derive(Clone, Copy)]
enum More {
    Edit,
    Share,
    Delete,
}

fn one(known: &Known<Recipes>, id: &str, recipe: &Recipe) -> Shell<Act> {
    let mark = known.book.mark(&id.to_owned(), Recipes::now(known));
    let ticked = known.ticked.value.get(id);
    let ingredients = recipe.ingredients.iter().enumerate().map(|(n, line)| {
        let words = line.words().to_owned();
        let done = ticked.is_some_and(|of| of.contains(&words));
        let tick = if done { Tick::On } else { Tick::Off };
        let tick = checkbox(words.as_str(), tick, Act::Tick(words.clone()));
        (n.to_string(), tick)
    });
    let steps = recipe
        .steps
        .iter()
        .enumerate()
        .map(|(n, step)| (n.to_string(), label(step.words())));
    let with = (!recipe.ingredients.is_empty())
        .then(|| ("ingredients", section("Ingredients", rows(ingredients))));
    let how = (!recipe.steps.is_empty()).then(|| ("steps", section("Method", numbered(steps))));
    let menu = Screen::Recipe(id.to_owned(), Over::Menu);
    Shell::new(
        recipe.head().under(mark),
        Back::To("Recipes".into(), Go::Act(Act::Show(Screen::Box)))
            .beside("More", Go::Act(Act::Show(menu))),
        halves(with.into_iter().chain(how)),
    )
}

/// The sheet that lies over an open recipe.
fn over_one(known: &Known<Recipes>, id: &str, recipe: &Recipe, over: &Over) -> Option<Node<Act>> {
    let show = |over| Screen::Recipe(id.to_owned(), over);
    // What the person wrote, also where it was not kept.
    let form_of = || match (
        known.book.mark(&id.to_owned(), Recipes::now(known)),
        known.wrote.value.last.get(id).map(|write| &write.what),
    ) {
        (Mark::Refused { .. }, Some(Last::Saved(form))) => form.clone(),
        (Mark::Refused { .. }, Some(Last::Removed(_)) | None)
        | (Mark::Quiet | Mark::StillTrying, _) => Draft::of(recipe),
    };
    match over {
        Over::Nothing => None,
        Over::Menu => {
            let edit = Action::new("Edit", Tone::Quiet, More::Edit);
            let rest = vec![
                Action::new("Share", Tone::Quiet, More::Share),
                Action::new("Delete", Tone::Destructive, More::Delete),
            ];
            Actions::new(edit, rest).ok().map(|actions| {
                let pick = |more: &More| match more {
                    More::Edit => Act::Show(show(Over::Editing(form_of()))),
                    More::Share => Act::Share,
                    More::Delete => Act::Show(show(Over::Confirm)),
                };
                action_sheet(
                    &sheet(recipe.title.words(), Lifted::More),
                    &actions,
                    pick,
                    Act::Show(show(Over::Nothing)),
                )
            })
        }
        Over::Confirm => Actions::new(Action::new("Delete", Tone::Destructive, ()), Vec::new())
            .ok()
            .map(|actions| {
                action_sheet(
                    &sheet("Delete this recipe?", Lifted::Confirm),
                    &actions.asked("It goes for everyone who shares the box.", "Keep it"),
                    |()| Act::Delete,
                    Act::Keep,
                )
            }),
        Over::Editing(draft) => form(EDIT, draft, show(Over::Nothing)),
    }
}

impl Writes for Recipes {
    fn replica(flags: &Flags) -> <Self as Shared>::Replica {
        let shelf = Writer::session(flags.run, &flags.actor, flags.epoch).and_then(|writer| {
            Shelf::open(
                &Constructors::default(),
                writer,
                &flags.store,
                &flags.device,
            )
        });
        RecipesReplica {
            store: shelf.expect("the page's own objects"),
            book: Computes::tab(),
        }
    }

    fn now(known: &Known<Recipes>) -> u64 {
        u64::from(known.ticks.value) * u64::from(TICK)
    }
}

type Told = prosopon::Effect<Handle, (), Never>;

impl HostedPage for Recipes {
    type Told = Told;
    type Input = prosopon::Input<Never, Handle, Handle, Handle, Beside>;
    type Reply = Reply<Handle, Handle>;

    fn told(effect: Effect, ask: impl FnMut(Ask) -> Handle) -> Told {
        effect.map(ask)
    }

    fn input(input: Self::Input, ask: impl FnOnce(Handle) -> Option<Ask>) -> Option<Act> {
        input
            .resolve(|h| ask(h).map(prosopon::Slot::<Never, Ask, Never>::Asked))
            .and_then(|input| heard(&input.bare()))
    }

    fn reply(
        reply: Self::Reply,
        text: Vec<u8>,
        ask: impl FnOnce(Handle) -> Option<Ask>,
    ) -> Option<Act> {
        reply
            .resolve(|h| ask(h).map(prosopon::Slot::<Never, Ask, Never>::Asked))
            .and_then(|reply| heard(&reply.with(text)))
    }
}

/// The page hears its clock and what came of a forgetting: it keeps nothing by itself and does not keep its place in the
/// address.
fn heard(input: &prosopon::Input<Never, Never, Ask, Never>) -> Option<Act> {
    match input {
        prosopon::Input::Answered {
            ask: Ask::Clock, ..
        } => Some(Act::Ticked),
        prosopon::Input::Kept {
            ask: Ask::Forget,
            keeping,
        } => Some(Act::Forgot(*keeping)),
        prosopon::Input::Answered {
            ask: Ask::Forget, ..
        }
        | prosopon::Input::Kept {
            ask: Ask::Clock, ..
        }
        | prosopon::Input::Moved { .. } => None,
        prosopon::Input::Context(never)
        | prosopon::Input::Held { ask: never, .. }
        | prosopon::Input::Changed { ask: never, .. }
        | prosopon::Input::Heard { ask: never, .. }
        | prosopon::Input::Opened { ask: never }
        | prosopon::Input::Lost { ask: never } => match *never {},
    }
}

#[cfg(target_arch = "wasm32")]
use prodrome::event::Actor;

#[cfg(target_arch = "wasm32")]
viewtree::export_element!(RecipesPage = viewtree::page::Paged<Recipes>);

/// The store of record, which the page's script answers the tab with.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub struct RecipesOffice {
    office: prosopon_store::office::Office<Book>,
    /// The person who is signed in at the tab.
    actor: Actor,
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
impl RecipesOffice {
    /// The box, for the page of `actor`.
    #[wasm_bindgen(constructor)]
    pub fn open(run: &str, actor: &str) -> Result<RecipesOffice, String> {
        Ok(RecipesOffice {
            office: office::open(run.parse()?)?,
            actor: Actor::new(actor).map_err(|error| error.to_string())?,
        })
    }

    /// The box, which refuses each write.
    #[must_use]
    pub fn keeping(self) -> RecipesOffice {
        RecipesOffice {
            office: self
                .office
                .judging(office::keeps as prosopon_store::office::Asks<Book>),
            ..self
        }
    }

    /// The flags of a tab over `device`, which is what the device held when the page opened.
    pub fn flags(&self, run: &str, epoch: u64, device: &str) -> Result<String, String> {
        let device: Device = prodrome_json::from_str(device).map_err(|error| error.to_string())?;
        let flags = Flags {
            actor: self.actor.to_string(),
            run: run.parse()?,
            epoch,
            standing: office::standing(&device).to_owned(),
            store: self.office.frame(&viewtree::replica::Needs::everything())?,
            device,
        };
        serde_json::to_string(&flags).map_err(|error| error.to_string())
    }

    pub fn send(&mut self, body: &str) -> Result<String, String> {
        self.office.send(&self.actor, body)
    }
}
