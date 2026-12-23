#![forbid(unsafe_code)]

//! A box of recipes that the people who share it keep together.

mod book;
pub mod office;
mod recipe;
mod seeds;

use std::collections::{BTreeMap, BTreeSet};

use components::{
    Action, Actions, Answered, Back, Body, Chosen, Disclosure, Empty, Field, Fold, Go, Heard,
    Inset, Kind, LayerId, Layout, Opener, Share, Sheet, Tick, Tone, Typed, action_sheet, button,
    button_unavailable, checkbox, chips, choice, column, field, item, label, list, numbered, page,
    row,
};
use prodrome_json::FromJson;
use prosopon::never::Never;
use prosopon_store::shelf::{Object, Shelf};
use serde::Serialize;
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
    /// How the device keeps the box.
    Keeping,
    /// Whether to forget it.
    Forgetting,
    /// The form of the recipe that is to have this id.
    Adding(String, Draft),
    Recipe(String, Over),
}

/// What this opening of the page wrote.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Wrote {
    /// No other opening has it, so the ids made here are new.
    pub opening: String,
    /// The last form saved of each recipe, for a save that was refused.
    pub forms: BTreeMap<String, Draft>,
}

impl Wrote {
    /// An id for a new recipe, until a form is saved under it.
    fn id(&self) -> String {
        format!("{}-{}", self.opening, self.forms.len())
    }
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
    wrote: Set<Wrote>,
    #[place(view)]
    standing: Set<String>,
    #[place(device)]
    ticked: Set<BTreeMap<String, BTreeSet<String>>>,
}

#[derive(Clone, Debug)]
pub enum Act {
    Began { opening: String, standing: String },
    Search(Heard),
    Light(Tag),
    Clear,
    Show(Screen),
    Write(Draft),
    Save,
    Delete,
    Share,
    Tick(String),
    Forget,
}

/// What a tab starts from.
#[derive(Clone, Debug, Serialize, FromJson)]
pub struct Flags {
    /// Who writes.
    pub actor: String,
    /// A name no other opening of the page has.
    pub opening: String,
    /// When it opened, in ms since 1970.
    pub epoch: u64,
    /// What the person is told of how the device keeps the box.
    pub standing: String,
    pub objects: Vec<Object>,
}

type Effect = prosopon::Effect<Never, (), Never>;

impl Page for Recipes {
    type State = Recipes;
    type Act = Act;
    type Effect = Effect;
    type Flags = Flags;

    fn init(flags: Flags) -> (Vec<Act>, Vec<Effect>) {
        let Flags {
            opening, standing, ..
        } = flags;
        (vec![Act::Began { opening, standing }], Vec::new())
    }

    fn act(known: &Known<Recipes>, act: Act) -> (Update<Recipes>, Vec<Effect>) {
        let screen = &known.screen.value;
        let open = match screen {
            Screen::Recipe(id, _) => known.book.value.get(id).map(|recipe| (id, recipe)),
            Screen::Box | Screen::Keeping | Screen::Forgetting | Screen::Adding(..) => None,
        };
        let wrote = |id: &str, form: &Draft| {
            let mut wrote = known.wrote.value.clone();
            wrote.forms.insert(id.to_owned(), form.clone());
            Recipes::wrote(wrote)
        };
        let mut effects = Vec::new();
        let update = match act {
            Act::Began { opening, standing } => {
                let forms = BTreeMap::new();
                Recipes::wrote(Wrote { opening, forms }).then(Recipes::standing(standing))
            }
            Act::Search(Heard::Typed(Typed(words))) => Recipes::search(words),
            Act::Search(Heard::Enter | Heard::Escape) => Update::none(),
            Act::Light(tag) => Recipes::lit(&known.lit.value ^ &BTreeSet::from([tag])),
            Act::Clear => Recipes::search(String::new()).then(Recipes::lit(BTreeSet::new())),
            Act::Show(screen) => Recipes::screen(screen),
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
                    let next = wrote(id, draft).then(Recipes::screen(next));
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
                Update::undoable::<RecipesBook>("Removed.", removed)
                    .then(wrote(id, &Draft::of(recipe)))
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
            // Every tab starts again when it is done.
            Act::Forget => {
                effects.push(Effect::Forget);
                Recipes::screen(Screen::Box)
            }
        };
        (update, effects)
    }

    fn view(known: &Known<Recipes>) -> Node<Act> {
        match &known.screen.value {
            Screen::Box | Screen::Keeping => shelf(known),
            Screen::Forgetting => view! { Div "" [ shelf(known), forgetting(), ] },
            Screen::Adding(_, draft) => {
                view! { Div "" [ shelf(known), form("Add a recipe", draft, Screen::Box), ] }
            }
            Screen::Recipe(id, over) => match known.book.value.get(id) {
                Some(recipe) => one(known, id, recipe, over),
                None => shelf(known),
            },
        }
    }
}

fn forgetting() -> Option<Node<Act>> {
    let asked = "Forget everything on this device? The box goes back to the recipes it came with. \
                 This cannot be undone.";
    let forget = Action::new("Forget everything", Tone::Destructive, Act::Forget);
    Actions::new(forget, Vec::new()).ok().map(|actions| {
        action_sheet(
            &sheet(asked, "forgetting"),
            &actions,
            Clone::clone,
            Act::Show(Screen::Box),
        )
    })
}

/// The new recipes that were refused, each with its form as it was saved.
fn unkept(known: &Known<Recipes>) -> Vec<(String, Node<Act>)> {
    let forms = known.wrote.value.forms.iter();
    forms
        .filter(|(id, _)| !known.book.value.contains_key(*id))
        .filter_map(|(id, form)| match Mark::of(known.book.gap_of(id), 0) {
            mark @ Mark::Refused { .. } => {
                let again = Act::Show(Screen::Adding(id.clone(), form.clone()));
                let row = item(form.title.as_str(), "").opens(Go::Act(again));
                Some((id.clone(), row.draw(mark)))
            }
            Mark::Quiet | Mark::StillTrying => None,
        })
        .collect()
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
        let forget = item("Forget everything", "").opens(Go::Act(Act::Show(Screen::Forgetting)));
        vec![column([
            ("standing", label(known.standing.value.as_str())),
            ("forget", forget.draw(Mark::Quiet)),
        ])]
    });
    let body = Layout::empty()
        .with("search", field(&searching, Act::Search))
        .with("tags", tag_chips(lit, Act::Light))
        .with("unkept", column(unkept(known)))
        .with("cards", cards)
        .with("more", more);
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
    let mark = Mark::of(known.book.gap_of(&id.to_owned()), 0);
    // What the person wrote, also where it was not kept.
    let form_of = || match mark {
        Mark::Refused { .. } => known.wrote.value.forms.get(id).cloned(),
        Mark::Quiet | Mark::StillTrying => None,
    };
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
                    More::Edit => Act::Show(show(Over::Editing(
                        form_of().unwrap_or_else(|| Draft::of(recipe)),
                    ))),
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
    let summary = match mark {
        Mark::Refused { words } => words.to_owned(),
        Mark::Quiet | Mark::StillTrying => recipe.summary(),
    };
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
    fn replica(flags: &Flags) -> <Self as Shared>::Replica {
        let shelf = Shelf::new(&flags.actor, flags.epoch, flags.objects.clone());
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
pub struct RecipesOffice {
    office: prosopon_store::office::Office<Book>,
    standing: &'static str,
}

/// Reads JSON from the page's script.
#[cfg(target_arch = "wasm32")]
fn told<T: FromJson>(json: &str) -> Result<T, String> {
    prodrome_json::from_str(json).map_err(|error| error.to_string())
}

#[cfg(target_arch = "wasm32")]
fn json(value: &impl Serialize) -> Result<String, String> {
    serde_json::to_string(value).map_err(|error| error.to_string())
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
impl RecipesOffice {
    /// The box over `device`, which is what the device held when the page opened.
    #[wasm_bindgen(constructor)]
    pub fn open(device: &str) -> Result<RecipesOffice, String> {
        let device: prosopon::Device = told(device)?;
        Ok(RecipesOffice {
            office: office::open(device.things())?,
            standing: office::standing(&device),
        })
    }

    /// The box, which refuses to remove a recipe.
    #[must_use]
    pub fn keeping(self) -> RecipesOffice {
        RecipesOffice {
            office: self.office.judging(office::keeps),
            ..self
        }
    }

    /// The flags of a tab of `actor`.
    pub fn flags(&self, actor: String, opening: String, epoch: u64) -> Result<String, String> {
        json(&Flags {
            actor,
            opening,
            epoch,
            standing: self.standing.to_owned(),
            objects: self.office.frame(&[])?.objects,
        })
    }

    /// What to keep of a send.
    pub fn things(&self, body: &str) -> Result<String, String> {
        let things = office::things(&prosopon_store::office::Sent::read(body)?.objects)?;
        json(
            &things
                .into_iter()
                .map(prosopon::Named::from)
                .collect::<Vec<_>>(),
        )
    }

    /// Takes what the device keeps.
    pub fn receive(&mut self, things: &str) -> Result<(), String> {
        self.office
            .receive(office::objects(&told::<Vec<prosopon::Thing>>(things)?)?)
    }

    pub fn send(&mut self, body: &str) -> Result<String, String> {
        self.office.send(body)
    }

    /// Answers a send that was not kept.
    pub fn refuse(&self, body: &str, words: &str) -> Result<String, String> {
        self.office.refuse(body, words)
    }
}
