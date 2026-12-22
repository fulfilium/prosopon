#![forbid(unsafe_code)]

//! A box of recipes that the people who share it keep together.

mod book;
pub mod office;
mod recipe;
mod seeds;

use std::collections::{BTreeMap, BTreeSet};

use components::{
    Action, Actions, Answered, Back, Chosen, Field, Fold, Go, Heard, Inset, Kind, LayerId, Layout,
    Opener, Role, Said, Share, Sheet, Switch, Tick, Tone, Typed, action_sheet, button,
    button_unavailable, checkbox, choice, column, field, label, list, page, row, toggle,
};
use prosopon::reply::Reply;
use prosopon_store::shelf::{Object, Shelf};
use viewtree::Handle;
use viewtree::gap::Row;
use viewtree::optic::All;
use viewtree::page::{HostedPage, Page, Writes};
use viewtree::replica::Computes;
use viewtree::state::{Known, Set, Shared, Update};
use viewtree::{Node, Parts, view};

use crate::book::{Book, Change, Entry};
use crate::recipe::{Course, Draft, Line, Named, Recipe, Tag, Unfit};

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
    Adding(Draft),
    Recipe(String, Over),
}

/// What makes the names of this tab's new recipes its own.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Names {
    pub prefix: String,
    pub made: u64,
}

#[derive(Parts)]
#[expect(
    dead_code,
    reason = "a struct of parts names them; it is never a value"
)]
#[store(Shelf<Book>)]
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
    names: Set<Names>,
    #[place(device)]
    ticked: Set<BTreeMap<String, BTreeSet<String>>>,
}

#[derive(Clone, Debug)]
pub enum Act {
    Began(String),
    Search(Heard),
    Light(Tag),
    Clear,
    Show(Screen),
    Write(Draft),
    Save,
    Delete,
    Undo(Change),
    Share,
    Tick(String),
}

/// Who writes, and the number that keeps one opening's writes apart from the next one's.
pub type Flags = (String, u64, Vec<Object>);

type Effect = prosopon::Effect<Change, (), prosopon::never::Never>;

impl Page for Recipes {
    type State = Recipes;
    type Act = Act;
    type Effect = Effect;
    type Flags = Flags;

    fn init((actor, epoch, _): Flags) -> (Vec<Act>, Vec<Effect>) {
        (vec![Act::Began(format!("{actor}-{epoch}"))], Vec::new())
    }

    fn act(known: &Known<Recipes>, act: Act) -> (Update<Recipes>, Vec<Effect>) {
        let screen = &known.screen.value;
        let open = match screen {
            Screen::Recipe(id, _) => known.book.value.get(id).map(|recipe| (id, recipe)),
            Screen::Box | Screen::Adding(_) => None,
        };
        let mut effects = Vec::new();
        let update = match act {
            Act::Began(prefix) => Recipes::names(Names { prefix, made: 0 }),
            Act::Search(Heard::Typed(Typed(words))) => Recipes::search(words),
            Act::Search(Heard::Enter | Heard::Escape) => Update::none(),
            Act::Light(tag) => {
                let mut lit = known.lit.value.clone();
                if !lit.remove(&tag) {
                    lit.insert(tag);
                }
                Recipes::lit(lit)
            }
            Act::Clear => Recipes::search(String::new()).then(Recipes::lit(BTreeSet::new())),
            Act::Show(screen) => Recipes::screen(screen),
            Act::Write(draft) => Recipes::screen(match screen {
                Screen::Adding(_) => Screen::Adding(draft),
                Screen::Recipe(id, _) => Screen::Recipe(id.clone(), Over::Editing(draft)),
                Screen::Box => Screen::Box,
            }),
            Act::Save => match screen {
                Screen::Adding(draft) => draft.recipe().map_or_else(
                    |_| Update::none(),
                    |recipe| {
                        let names = &known.names.value;
                        let id = format!("{}-{}", names.prefix, names.made);
                        let entry = Entry::Put(recipe);
                        Recipes::book(Change { id, entry })
                            .then(Recipes::names(Names {
                                made: names.made + 1,
                                ..names.clone()
                            }))
                            .then(Recipes::screen(Screen::Box))
                    },
                ),
                Screen::Recipe(id, Over::Editing(draft)) => draft.recipe().map_or_else(
                    |_| Update::none(),
                    |recipe| {
                        let entry = Entry::Put(recipe);
                        Recipes::book(Change {
                            id: id.clone(),
                            entry,
                        })
                        .then(Recipes::screen(Screen::Recipe(id.clone(), Over::Nothing)))
                    },
                ),
                Screen::Box | Screen::Recipe(..) => Update::none(),
            },
            Act::Delete => open.map_or_else(Update::none, |(id, recipe)| {
                let undo = Change {
                    id: id.clone(),
                    entry: Entry::Put(recipe.clone()),
                };
                effects.push(Effect::Offer {
                    words: "Removed.".into(),
                    label: "Undo".into(),
                    ask: undo,
                });
                Recipes::book(Change {
                    id: id.clone(),
                    entry: Entry::Remove,
                })
                .then(Recipes::screen(Screen::Box))
            }),
            Act::Undo(change) => Recipes::book(change),
            Act::Share => open.map_or_else(Update::none, |(id, recipe)| {
                effects.push(Effect::Copy {
                    text: recipe.text(),
                });
                Recipes::screen(Screen::Recipe(id.clone(), Over::Nothing))
            }),
            Act::Tick(ingredient) => open.map_or_else(Update::none, |(id, _)| {
                let mut ticked = known.ticked.value.clone();
                let of = ticked.entry(id.clone()).or_default();
                if !of.remove(&ingredient) {
                    of.insert(ingredient);
                }
                Recipes::ticked(ticked)
            }),
        };
        (update, effects)
    }

    fn view(known: &Known<Recipes>) -> Node<Act> {
        match &known.screen.value {
            Screen::Box => shelf(known),
            Screen::Adding(draft) => {
                view! { Div "" [ shelf(known), form("Add a recipe", draft, Screen::Box), ] }
            }
            Screen::Recipe(id, over) => match known.book.value.get(id) {
                Some(recipe) => one(known, id, recipe, over),
                None => shelf(known),
            },
        }
    }
}

/// The one view a layout has been gathered into.
fn laid<M>(layout: Layout<M>) -> Option<Node<M>> {
    layout.into_parts().pop().map(|(_, view)| view)
}

fn each<M>(views: impl IntoIterator<Item = Node<M>>) -> impl Iterator<Item = Layout<M>> {
    views
        .into_iter()
        .enumerate()
        .map(|(n, view)| Layout::one(n.to_string(), view))
}

/// The views there are, one under another.
fn under<M>(key: &str, views: impl IntoIterator<Item = Option<Node<M>>>) -> Option<Node<M>> {
    laid(column(key, each(views.into_iter().flatten())))
}

fn chips<A: Clone + 'static>(lit: &BTreeSet<Tag>, flip: impl Fn(Tag) -> A) -> Option<Node<A>> {
    let chip = |&tag: &Tag| {
        let state = if lit.contains(&tag) {
            Switch::On
        } else {
            Switch::Off
        };
        toggle(Role::Pressed, tag.word(), state, Go::Act(flip(tag)))
    };
    laid(row("tags", each(Tag::ALL.iter().map(chip))))
}

fn shelf(known: &Known<Recipes>) -> Node<Act> {
    let (search, lit) = (&known.search.value, &known.lit.value);
    let shown: BTreeMap<String, Recipe> = known
        .book
        .value
        .iter()
        .filter(|(_, recipe)| recipe.matches(search, lit))
        .map(|(id, recipe)| (id.clone(), recipe.clone()))
        .collect();
    let filtered = !search.trim().is_empty() || !lit.is_empty();
    let asked: Vec<_> = lit.iter().map(|tag| tag.word()).collect();
    let empty = if filtered {
        let search = Line::of(search).map(|s| s.words().to_owned());
        let asked = asked.iter().copied().map(str::to_owned).chain(search);
        format!(
            "Nothing matches {}",
            asked.collect::<Vec<_>>().join(" and ")
        )
    } else {
        "No recipes yet".to_owned()
    };
    let cards = list(
        &All::<BTreeMap<String, Recipe>>::new(),
        &shown,
        Answered::of(&known.book),
        0,
        "recipes",
        &empty,
        |_, recipe, mark| {
            let summary = recipe.summary();
            let row = Row {
                class: "recipe",
                title: recipe.title.words(),
                state: &summary,
                press: ("Open", ()),
            };
            row.draw(mark)
        },
        |id| format!("recipe-{id}"),
        |id, ()| Act::Show(Screen::Recipe(id.clone(), Over::Nothing)),
    );
    let press = match (Answered::of(&known.book), shown.is_empty(), filtered) {
        (Answered::In, true, true) => Some(button("Clear", Go::Act(Act::Clear))),
        (Answered::In, true, false) | (Answered::In, false, _) | (Answered::Waiting, ..) => None,
    };
    let searching = Field::new(
        "search",
        "Search",
        Kind::Search { most: None },
        search.as_str(),
    );
    let body = view! { Div "" [ under("box", [
        Some(field(&searching, Act::Search)),
        chips(lit, Act::Light),
        Some(label("missing: card")),
        Some(cards),
        press,
        Some(label("missing: floating button")),
        Some(button("Add", Go::Act(Act::Show(Screen::Adding(Draft::blank()))))),
    ]), ] };
    page("Recipes", Back::Nowhere, body)
}

fn sheet(open: &str, over: &'static str) -> Sheet {
    let fold = Fold::Open;
    Sheet::new(
        LayerId(over),
        open,
        fold,
        over,
        Share::FULL,
        Inset::NONE,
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
        Kind::Line { most: None },
        draft.title.as_str(),
    );
    let time = Field::new(
        "time",
        "Time in minutes",
        Kind::Line { most: None },
        draft.time.as_str(),
    );
    let unfit = draft.recipe().err();
    let title = match unfit {
        Some(why @ Unfit::Untitled) => title.hint(why.words()),
        Some(Unfit::Time) | None => title,
    };
    let time = match unfit {
        Some(why @ Unfit::Time) => time.said(Said::Refused(why.words().into())),
        Some(Unfit::Untitled) | None => time,
    };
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
    let tags = chips(&draft.tags, |tag| {
        let mut next = draft.clone();
        if !next.tags.remove(&tag) {
            next.tags.insert(tag);
        }
        Act::Write(next)
    });
    let rows: Vec<Node<Act>> = draft
        .ingredients
        .iter()
        .filter_map(|(&n, words)| {
            let id = format!("ingredient-{n}");
            let line = Field::new(id, "Ingredient", Kind::Line { most: None }, words.as_str());
            let typed = draft.clone();
            let mut without = draft.clone();
            without.ingredients.remove(&n);
            let typing = field(&line, move |heard| match heard {
                Heard::Typed(Typed(words)) => {
                    let mut next = typed.clone();
                    next.ingredients.insert(n, words);
                    Act::Write(next)
                }
                Heard::Enter | Heard::Escape => Act::Write(typed.clone()),
            });
            let remove = button("Remove", Go::Act(Act::Write(without)));
            laid(row("ingredient", each([typing, remove])))
        })
        .collect();
    let mut longer = draft.clone();
    longer.another_row();
    let save = match unfit {
        None => button("Save", Go::Act(Act::Save)),
        Some(why) => button_unavailable("Save", why.words()),
    };
    sheet(heading, "form").drawn(Act::Show(shut), || {
        let parts = [
            field(&title, write(|draft, words| draft.title = words)),
            field(&time, write(|draft, words| draft.time = words)),
            courses,
        ];
        let rest = [
            tags,
            laid(column("ingredients", each(rows))),
            Some(button("Add ingredient", Go::Act(Act::Write(longer)))),
            Some(save),
        ];
        under("form", parts.into_iter().map(Some).chain(rest))
            .into_iter()
            .collect()
    })
}

#[derive(Clone, Copy)]
enum More {
    Edit,
    Share,
    Delete,
}

fn one(known: &Known<Recipes>, id: &str, recipe: &Recipe, over: &Over) -> Node<Act> {
    let show = |over| Screen::Recipe(id.to_owned(), over);
    let ticked = known.ticked.value.get(id);
    let ingredients: Vec<Node<Act>> = recipe
        .ingredients
        .iter()
        .map(|line| {
            let words = line.words().to_owned();
            let done = ticked.is_some_and(|of| of.contains(&words));
            let tick = if done { Tick::On } else { Tick::Off };
            checkbox(words.as_str(), tick, Act::Tick(words.clone()))
        })
        .collect();
    let steps: Vec<Node<Act>> = recipe
        .steps
        .iter()
        .map(|step| label(step.words()))
        .collect();
    let lying = match over {
        Over::Nothing => None,
        Over::Menu => {
            let edit = Action::new("Edit", Tone::Plain, More::Edit);
            let rest = vec![
                Action::new("Share", Tone::Plain, More::Share),
                Action::new("Delete", Tone::Destructive, More::Delete),
            ];
            Actions::new(edit, rest).ok().map(|actions| {
                let pick = |more: &More| match more {
                    More::Edit => Act::Show(show(Over::Editing(Draft::of(recipe)))),
                    More::Share => Act::Share,
                    More::Delete => Act::Show(show(Over::Confirm)),
                };
                action_sheet(
                    &sheet(recipe.title.words(), "more"),
                    &actions,
                    pick,
                    Act::Show(show(Over::Nothing)),
                )
            })
        }
        Over::Confirm => Actions::new(Action::new("Delete", Tone::Destructive, ()), Vec::new())
            .ok()
            .map(|actions| {
                let asked = "Delete this recipe? It goes for everyone who shares the box.";
                action_sheet(
                    &sheet(asked, "confirm"),
                    &actions,
                    |()| Act::Delete,
                    Act::Show(show(Over::Nothing)),
                )
            }),
        Over::Editing(draft) => form("Edit the recipe", draft, show(Over::Nothing)),
    };
    let summary = recipe.summary();
    let body = view! { Div "" [ under("recipe", [
        Some(label(summary.as_str())),
        Some(button("More", Go::Act(Act::Show(show(Over::Menu))))),
        laid(column("ingredients", each(ingredients))),
        Some(label("missing: numbered rows")),
        laid(column("steps", each(steps))),
    ]), lying, ] };
    page(
        recipe.title.words(),
        Back::To("Recipes".into(), Go::Act(Act::Show(Screen::Box))),
        body,
    )
}

impl Writes for Recipes {
    fn replica((actor, epoch, objects): &Flags) -> <Self as Shared>::Replica {
        let shelf = Shelf::new(actor, *epoch, objects.clone());
        RecipesReplica {
            store: shelf.expect("the page's own objects"),
            book: Computes::tab(),
        }
    }

    fn now(_: &Known<Recipes>) -> u64 {
        0
    }
}

type Told = prosopon::Effect<Handle, (), prosopon::never::Never>;

impl HostedPage for Recipes {
    type Told = Told;
    type Input = viewtree::node::Never;
    type Reply = Reply<Handle, Handle>;

    fn told(effect: Effect, ask: impl FnMut(Change) -> Handle) -> Told {
        effect.map(ask)
    }

    fn input(
        input: viewtree::node::Never,
        _: impl FnOnce(Handle) -> Option<Change>,
    ) -> Option<Act> {
        match input {}
    }

    fn reply(
        reply: Reply<Handle, Handle>,
        _: Vec<u8>,
        ask: impl FnOnce(Handle) -> Option<Change>,
    ) -> Option<Act> {
        match reply {
            Reply::Answered { ask: handle } => ask(handle).map(Act::Undo),
            Reply::Held { .. } => None,
        }
    }
}

impl viewtree::Kinded for Change {
    fn kind(&self) -> &'static str {
        "Undo"
    }
}

#[cfg(target_arch = "wasm32")]
viewtree::export_element!(RecipesPage = viewtree::page::Paged<Recipes>);

/// The store of record, which the page's script answers the tab with.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub struct RecipesOffice(office::Office);

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
impl RecipesOffice {
    #[wasm_bindgen(constructor)]
    pub fn open() -> Result<RecipesOffice, String> {
        office::Office::open().map(RecipesOffice)
    }

    /// The flags of the tab named `actor`, as JSON.
    pub fn flags(&self, actor: &str, epoch: u32) -> Result<String, String> {
        self.0.flags(actor, u64::from(epoch))
    }

    pub fn send(&mut self, body: &str) -> Result<String, String> {
        self.0.send(body)
    }
}
