#![forbid(unsafe_code)]

//! A box of recipes that the people who share it keep together.

mod book;
pub mod office;
mod recipe;
mod seeds;

use std::collections::{BTreeMap, BTreeSet};

use components::{
    Action, Actions, Answered, Back, Body, Chosen, Empty, Field, Fold, Go, Heard, Inset, Kind,
    LayerId, Layout, Opener, Share, Sheet, Tick, Tone, Typed, action_sheet, button,
    button_unavailable, checkbox, chips, choice, column, field, item, label, list, numbered, page,
    row,
};
use prosopon::never::Never;
use prosopon_store::shelf::{Object, Shelf};
use viewtree::Handle;
use viewtree::gap::Mark;
use viewtree::optic::All;
use viewtree::page::{HostedPage, Page, Writes};
use viewtree::replica::Computes;
use viewtree::state::{Known, Set, Shared, Update};
use viewtree::{Node, Parts, view};

use crate::book::{Book, Change, Entry};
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
    Share,
    Tick(String),
}

/// Who writes, and the number that keeps one opening's writes apart from the next one's.
pub type Flags = (String, u64, Vec<Object>);

type Effect = prosopon::Effect<Never, (), Never>;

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
            Act::Light(tag) => Recipes::lit(&known.lit.value ^ &BTreeSet::from([tag])),
            Act::Clear => Recipes::search(String::new()).then(Recipes::lit(BTreeSet::new())),
            Act::Show(screen) => Recipes::screen(screen),
            Act::Write(draft) => Recipes::screen(match screen {
                Screen::Adding(_) => Screen::Adding(draft),
                Screen::Recipe(id, _) => Screen::Recipe(id.clone(), Over::Editing(draft)),
                Screen::Box => Screen::Box,
            }),
            Act::Save => {
                let written = match screen {
                    Screen::Adding(draft) => {
                        let names = &known.names.value;
                        let id = format!("{}-{}", names.prefix, names.made);
                        let made = names.made + 1;
                        let next = Recipes::names(Names {
                            made,
                            ..names.clone()
                        });
                        Some((draft, id, next.then(Recipes::screen(Screen::Box))))
                    }
                    Screen::Recipe(id, Over::Editing(draft)) => {
                        let shut = Screen::Recipe(id.clone(), Over::Nothing);
                        Some((draft, id.clone(), Recipes::screen(shut)))
                    }
                    Screen::Box | Screen::Recipe(..) => None,
                };
                let saved = written.and_then(|(draft, id, next)| {
                    let entry = Entry::Put(draft.recipe().ok()?);
                    Some(Recipes::book(Change { id, entry }).then(next))
                });
                saved.unwrap_or_else(Update::none)
            }
            Act::Delete => open.map_or_else(Update::none, |(id, recipe)| {
                let write = |entry| Change {
                    id: id.clone(),
                    entry,
                };
                let removed = (write(Entry::Remove), write(Entry::Put(recipe.clone())));
                Update::undoable::<RecipesBook>("Removed.", [removed])
                    .then(Recipes::screen(Screen::Box))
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
        let words = format!(
            "Nothing matches {}",
            asked.collect::<Vec<_>>().join(" and ")
        );
        Empty::Press(words, "Clear".into(), Go::Act(Act::Clear))
    } else {
        "No recipes yet".into()
    };
    let cards = list(
        &All::<BTreeMap<String, Recipe>>::new(),
        &shown,
        Answered::of(&known.book),
        0,
        "recipes",
        empty,
        // The recipes that match are a copy without the marks, which stay with the part.
        |id, recipe, _| {
            item(recipe.title.words(), recipe.summary())
                .opens(Go::Act(()))
                .draw(Mark::of(known.book.gap_of(id), 0))
        },
        |id| format!("recipe-{id}"),
        |id, ()| Act::Show(Screen::Recipe(id.clone(), Over::Nothing)),
    );
    let searching = Field::new(
        "search",
        "Search",
        Kind::Search { most: None },
        search.as_str(),
    );
    let add = Go::Act(Act::Show(Screen::Adding(Draft::blank())));
    let body = Layout::empty()
        .with("search", field(&searching, Act::Search))
        .with("tags", tag_chips(lit, Act::Light))
        .with("cards", cards);
    let body = Body::Acting(column(body), "Add".into(), add);
    page("Recipes", Back::Nowhere, body)
}

fn tag_chips<A: Clone + 'static>(lit: &BTreeSet<Tag>, press: impl Fn(Tag) -> A) -> Node<A> {
    let options = Tag::ALL.iter().map(|&tag| (tag, tag.word().into()));
    chips("Tags", lit, options, |&tag| Go::Act(press(tag)))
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
    let rows: Vec<(String, Node<Act>)> = draft
        .ingredients
        .iter()
        .map(|(&n, words)| {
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
            let line = row([("words", typing), ("remove", remove)]);
            (n.to_string(), line)
        })
        .collect();
    let mut longer = draft.clone();
    longer.another_row();
    let save = match draft.recipe().err() {
        None => button("Save", Go::Act(Act::Save)),
        Some(why) => button_unavailable("Save", why.words()),
    };
    sheet(heading, "form").drawn(Act::Show(shut), || {
        let add = button("Add ingredient", Go::Act(Act::Write(longer)));
        vec![column([
            (
                "title",
                field(&title, write(|draft, words| draft.title = words)),
            ),
            (
                "time",
                field(&time, write(|draft, words| draft.time = words)),
            ),
            ("course", courses),
            ("tags", tags),
            ("ingredients", column(rows)),
            ("longer", add),
            ("save", save),
        ])]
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
    let read = column([
        ("summary", label(summary.as_str())),
        ("more", button("More", Go::Act(Act::Show(show(Over::Menu))))),
        ("ingredients", column(ingredients)),
        ("steps", numbered(steps)),
    ]);
    let body = view! { Div "" [ read, lying, ] };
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

type Told = prosopon::Effect<Handle, (), Never>;

impl HostedPage for Recipes {
    type Told = Told;
    type Input = viewtree::node::Never;
    type Reply = viewtree::node::Never;

    fn told(effect: Effect, ask: impl FnMut(Never) -> Handle) -> Told {
        effect.map(ask)
    }

    fn input(input: Self::Input, _: impl FnOnce(Handle) -> Option<Never>) -> Option<Act> {
        match input {}
    }

    fn reply(
        reply: Self::Reply,
        _: Vec<u8>,
        _: impl FnOnce(Handle) -> Option<Never>,
    ) -> Option<Act> {
        match reply {}
    }
}

#[cfg(target_arch = "wasm32")]
viewtree::export_element!(RecipesPage = viewtree::page::Paged<Recipes>);

/// The store of record, which the page's script answers the tab with.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub struct RecipesOffice(prosopon_store::office::Office<book::Book>);

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
impl RecipesOffice {
    #[wasm_bindgen(constructor)]
    pub fn open() -> Result<RecipesOffice, String> {
        office::open().map(RecipesOffice)
    }

    /// The box, which refuses to remove a recipe.
    pub fn keeping() -> Result<RecipesOffice, String> {
        office::open().map(|office| RecipesOffice(office.judging(office::keeps)))
    }

    /// The flags of the tab named `actor`, as JSON.
    pub fn flags(&self, actor: &str, epoch: u32) -> Result<String, String> {
        office::flags(&self.0, actor, u64::from(epoch))
    }

    pub fn send(&mut self, body: &str) -> Result<String, String> {
        self.0.send(body)
    }
}

#[cfg(test)]
mod tests {
    use viewtree::Program as _;
    use viewtree::page::{Model, Msg, Paged};

    use super::{Act, Over, Recipes, Screen, office};

    /// The page gives a removal its inverse, and nothing but this test says that the two together change nothing.
    #[test]
    fn a_recipe_removed_and_undone_is_the_recipe_it_was() -> Result<(), String> {
        let objects = office::open()?.frame(&[])?.objects;
        let (mut page, _) = Paged::<Recipes>::init(("ada".to_owned(), 0, objects));
        let book = |page: &Model<Recipes>| {
            let known = page.known().map_err(str::to_owned)?;
            Ok::<_, String>(known.book.value.clone())
        };
        let before = book(&page)?;
        assert!(!before.is_empty());
        for id in before.keys() {
            let shown = Act::Show(Screen::Recipe(id.clone(), Over::Confirm));
            Paged::update(&mut page, Msg::Act(shown));
            Paged::update(&mut page, Msg::Act(Act::Delete));
            assert!(!book(&page)?.contains_key(id));
            Paged::update(&mut page, Msg::Undo);
            assert_eq!(book(&page)?, before);
        }
        Ok(())
    }
}
