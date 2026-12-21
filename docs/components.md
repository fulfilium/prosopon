# Components: what one is, how they compose, what makes one reusable

Status: plan, no code. Written against Prosopon `master` at #68 (`7e193f5`). It is the design of
the library `crates/components` as a whole, not of one component. Code in it is illustrative and
not compiled.

The question it answers: the one application built on Prosopon still draws most of its interface by
hand (cards, rows with actions, lists, chips, notices, confirms, empty and loading states, menus),
although `crates/components` exists. Why, and what the library must be so that a second
application is built from it and draws nothing by hand.

The short answer. Today there are three shapes of "a part": `components::Component` (a static
`step` and `view` over a state and a lent reading), `clocked::Part` with `viewtree::View` (a
machine with a view, composed by `#[derive(Part, Views)]`), and `viewtree::state::Part` (a value
of the page's state and its events). Beside them, `viewtree::kit` and `viewtree::gap::Mark` draw
nodes from classes the caller chooses. An application that wants a row with an action finds no
row, four ways to make one, and writes it by hand. This paper keeps one shape, a machine with a
view, composed by the derive and held in the page through the lens/part form of
`docs/one-machine.md`; it moves the look to tokens; and it makes a catalogue, the gallery, that
draws, tests and pictures every component in every state from one list.

## 1. What a component is

### Meaning

A component `C` is a Mealy machine with a view, over a reading it is lent:

```
σ : C                      its own state (often nothing: ())
λ : Lent                   what it reads of its owner, for one step or one draw
E : Ev                     what the person does to it
O : Out                    what it tells its owner: a decision, never an effect

step : σ × λ × E → σ × [O]
view : σ × λ → Node E
reading : σ → Reading      what an owner or a test may read of σ
reset : σ                  the state it starts in
```

`view` is a function: the same `(σ, λ)` draws the same nodes, and draws them again with no patch.
Every handler in `view` makes an `E`, and `step` takes every `E`. That is the whole denotation.
The rest of this section is what each part of it carries.

**Its states, decided once.** A component that writes something the person cares about (a row's
action, a toggle that is saved, a sheet that adds) does not decide per page what each standing of
that write looks like. Its `λ` holds the standing as `viewtree::gap::Mark`, which is read from
`Known` (`Mark::of(known.part.gap_of(row), now)`); it never holds a flag of its own for any of
them. The table of what the person sees is the library's, the same for every component:

| State | What the person sees at phone width (390 pt) | Shown or hidden |
|---|---|---|
| before | the row, its title, its secondary line, its one press | shown |
| just tapped (under 100 ms) | the row in its new standing: "Done" in place of "Open", the press now "Undo" | shown, and it is the same picture as done |
| on its way | nothing; the row in place is the answer | hidden for 10 s; then the secondary line says "Not saved yet. Still trying." in its own height |
| kept here | nothing on the row; one line pinned to the bottom of the viewport for the page: "Offline. Your changes are kept on this device and go when the connection is back." | hidden on the row; one line per page |
| refused | the store's words in place of the secondary line, clipped to one line, whole in the row's label; the press says "Try again" at its own size | shown |
| done | the same as just tapped | shown |
| undone | an act that removes something (a row leaves its list) is followed by a toast at the bottom, "Removed. Undo", for 5 s; an act that changes a standing in place has its own press as its undo | shown only where the act removes |

So the person sees two things for nearly every act: the tap took, and, rarely, a refusal or a loss
in words. On its way and done are one picture. A mark never adds a line: the words take the place of
the secondary text and the press keeps its size, so no row moves and the Still gate is untouched.
This table is what `gap.rs` and `one-machine.md` already decide for the example's task rows; here
it becomes the only way a component can draw a standing, because the drawing of each `Mark` lives
in the components that take one, and no caller passes a class or words for it.

**Motion on the frame clock.** A component that moves (a sheet opening, a share settling) keeps
its motion as a `Settle` in its `σ` or its owner's: a closed form of the instant and the last
`set`, stepped by the display clock (`docs/design-machines.md` §5). A late frame or none leaves the
same picture. Durations are tokens (section 3), never numbers in a component; with reduced motion
the host sets every duration to 0, which `Settle::set` already reads as rest.

**Its laws.** Section 4.

### What of today's `Component` already is this, and what changes

`components::Component` is exactly the pair `(step, view)` above, written as two static functions
over `(State, Lent)`. Its laws (idempotent draw, events closed, thumb size, every press answers) are
the right ones. What it lacks is composition: nothing builds a product or a sum of `Component`s,
so a page that holds two of them routes their events by hand. `clocked::Part` with
`viewtree::View` is the same pair with `σ` as `self`, and it composes: `#[derive(Part, Views)]`
writes the product (events routed by field, each field lent its own part of the store) and the sum,
and `clocked::Keyed` is the keyed list. Its own documentation already writes a component this way
(`group: Choice<GroupId>` lent a `ChoiceLent`).

So the change is a rename of the form, not of the idea:

- `Component` goes. Every component implements `clocked::Part` (with `Clock = gesture::Events`)
  and `viewtree::View`. A component that holds nothing, as most do today ("the page holds the
  state; the part holds nothing"), is a zero-sized type whose `Lent` carries what the page holds.
  `Button`, `Choice`, `Toggle`, `Checkbox`, `Field`, `Label` and `Sheet` move this way; `Fold`,
  `Grab`, `Seat` and `Layers` already are this.
- The props that today are built into the component value (`Button::new(label, availability)`)
  become its `Lent`, so a component's type names no data and the same component is lent new data
  each draw.
- `laws.rs` takes `P: Part + View` in place of `C: Component`. The checks are unchanged.

## 2. How components compose

### One form

A component is a `Part` with a `View`. A page is a product of parts. There is no second mechanism:

- **A product** (a card that holds a header, a field and a list) is a struct with
  `#[derive(Part, Views)]`. Each field is lent its part of the owner's reading through a getter,
  the `get` of a lens. Its events are the sum of the fields' events, its outputs the sum of their
  outputs. `views(&self, lent)` returns the record of the fields' views, each already mapped into
  the owner's events, for the owner to place.
- **A sum** (a page region that is a loading state, an empty state or a list) is an enum of parts
  with the same derive. Which variant it is in is the owner's choice, by a new value.
- **A keyed list** (a list holds cards, a card holds rows) is `clocked::Keyed<K, C, S, N>`, lent per
  key by `fn(&S, &K) -> Option<C::Lent>`. A key that has gone answers `Gone` and steps nothing.
- **A slot** (a card's body, a sheet's body) is a type parameter: `Card<B: Part + View>`. The card
  lays out `B`'s view; it never takes a `Vec<Node>` from the caller, so every handler inside it is
  still one of the tree's own events. Inert content (a typeset title, an icon) is
  `Node<Never>`, as `disclosure::Header::Drawn` already takes, so it can hold no handler.

**Where `σ` lives.** The page's state is `#[derive(Parts)]`, and the tree of components is one
field of it, placed in the view: `#[place(view)] ui: Set<Ui>`. Its lens is the field: `get` is
`known.ui.value`, `put` is `State::ui(σ')`. The page's act for a component event steps a copy:

```
act(k, Ui(e)) = let (σ', outs) = step(k.ui.value, lent(k), e)
                in  State::ui(σ') · fold(outs)
```

`step` here is the tree's, which the derive routes to the one leaf the event names. So the page's
act is one composed update, and a component's own state is a view part like any other: lost when
the page closes, never sealed, never sent. Nothing in the runtime changes. The one new function is
in `viewtree::state`, beside `Update::over`:

```rust
impl<S: Parts> Update<S> {
    /// Steps the component tree in field `F` by `ev`, lent `lent`; the update sets its new state.
    fn step<F, C>(known: &S::Known, lent: C::Lent<'_>, ev: C::Ev) -> (Self, Vec<C::Out>)
    where F: Field<S, P = Set<C>>, C: Part + Clone + Default + PartialEq + Debug;
}
```

It ticks the event clock as `Folds` does today.

### One small page, written this way

A reading list: books shared through a store, a field to add one, each row with a press that marks
it read. Nothing here is drawn by hand.

```rust
#[derive(Parts)]
#[store(Shelf<Books>)]
struct State {
    #[place(shared = "books")] books: Books,
    #[place(device)]           draft: Set<String>,
    #[place(view)]             ui: Set<Ui>,
}

/// The page's components: a card whose body is an add field above a list of rows.
#[derive(Part, Views, Clone, Default, PartialEq, Debug)]
#[part(clock = Events, lent = Known<State>)]
struct Ui {
    #[part(lent = |k: &Known<State>| CardLent { title: "Reading", body: k })]
    card: Card<Shelf>,
}

#[derive(Part, Views, Clone, Default, PartialEq, Debug)]
#[part(clock = Events, lent = Known<State>)]
struct Shelf {
    #[part(lent = |k: &Known<State>| FieldLent::line("Add a book", &k.draft.value))]
    add: Field,
    #[part(lent = |k: &Known<State>| match (k.books.at, k.books.value.is_empty()) {
        (None, _) => ListLent::Loading,                     // the store has not answered
        (Some(_), true) => ListLent::Empty("No books yet. Add one above."),
        (Some(_), false) => ListLent::Rows(k.books.value.keys()),
    })]
    rows: List<BookId, ActionRow>,           // Keyed, lent per key below
}

fn row_lent<'k>(k: &'k Known<State>, id: &BookId) -> Option<RowLent<'k>> {
    let book = k.books.value.get(id)?;
    Some(RowLent {
        title: &book.title,
        secondary: book.standing.words(),    // "Unread" or "Read"
        press: book.standing.press(),        // "Read" or "Undo"
        mark: Mark::of(k.books.gap_of(id), now(k)),
    })
}

enum Act { Ui(UiEv) }

fn act(k: &Known<State>, Act::Ui(ev): Act) -> (Update<State>, Vec<Effect>) {
    let (set, outs) = Update::step::<State::ui, Ui>(k, k, ev);
    let writes = outs.into_iter().map(|out| match out {
        UiOut::Card(CardOut::Body(ShelfOut::Add(field::Out::Typed(t)))) => State::draft(t),
        UiOut::Card(CardOut::Body(ShelfOut::Add(field::Out::Enter))) =>
            State::books.write(Event::Add(k.draft.value.clone())).then(State::draft(String::new())),
        UiOut::Card(CardOut::Body(ShelfOut::Rows((id, row::Out::Pressed)))) =>
            State::books.write(Event::Flip(id)),
    });
    (writes.fold(set, Update::then), vec![])
}

fn view(k: &Known<State>) -> Node<Act> {
    k.ui.value.view(k).map(Act::Ui)          // the card, its field, its rows, each row's mark
}
```

The page holds no "sending", no "refused", no loading flag and no class: a list is lent one of
three cases, `Loading`, `Empty(words)` or `Rows(keys)`, so it cannot be loading and empty at once;
a row's standing is its `Mark`; and the look is the tokens'. The long match on `outs` is the cost of the product's nested sums; the derive's
shapes (`UiField::Card(..)`) keep it flat enough, and the reuse application (section 7) counts it.

## 3. What makes a component reusable

A component is reusable by an application that is not the first one when that application can use
it without reading its source, without naming anything of the first application, and without
choosing how it looks piece by piece. Four rules, each checkable.

**No application type in any signature.** A component is generic in what it is about (`K` for a
key, `T` for a choice's value) and names no store, page, route or row type of an application. The
`Lent` is the component's own struct of borrows (`RowLent<'k>`), which the application fills from
its own state in the getter. This holds today for every module of `crates/components`, and the
crate's dependencies (`clocked`, `scene`, `viewtree`, `serde`, `ts-rs`) prove it: it cannot name an
application crate, because it depends on none.

**Tokens for look, not classes chosen by the caller.** The caller chooses what a component says and
what it is for (`Tone::Destructive` for an action that deletes), never a class. Today
`viewtree::kit::{para, button, disclosure}` and `Mark::{row_class, secondary, press}` take a class
from the caller, and the example's `row.rs` writes `Attr::Class` itself; that is how one page's
look leaks into the next. The look is one set of custom properties with a default for each, in one
file, `web/src/prosopon/tokens.css`, read by `components.css`:

| Kind | Tokens |
|---|---|
| colour | `--ink`, `--ink-muted`, `--surface`, `--rule`, `--primary`, `--on-primary`, `--tint`, `--destructive`, `--scrim` |
| space | `--s-1` to `--s-6`, `--tap` (44 px, the thumb), `--line` |
| type | `--f-sans`, `--t-body`, `--t-small`, `--t-tiny` |
| shape | `--r-pill`, `--r-card` |
| motion | `--m-quick` (120 ms), `--m-sheet` (280 ms), `--m-toast` (5 s) |
| layer | `--z-sheet`, `--z-toast` |

`components.css` already reads these names, but has no defaults, so each application today must set
all of them before anything draws right. With defaults, a new application draws correctly with no
stylesheet of its own, and a theme is a block that sets some of these values on `:root`. The motion
durations are Rust constants in one module, `components::motion` (`sheet::OVER_MS` moves there),
and `tokens.css`'s motion block is written from them by the contract test, as `contract.rs` already
writes the wire types, so Rust and CSS cannot disagree.

**A catalogue: the README and a gallery.** The README lists each component in one line: what it is
for, in the person's words. The gallery is a page in this repository (`crates/prosopon-gallery`,
`web/src/gallery`) that draws every component in every state of its table, one under another,
each with its name and state as a heading. Every component provides that list once, as data:

```rust
/// The states a component is drawn and tested in: a name, its own state, and what it is lent.
pub trait Catalogued: Part + View {
    type Props;                                         // owns what `Lent` borrows
    fn states() -> Vec<(&'static str, Self, Self::Props)>;
    fn lend(props: &Self::Props) -> Self::Lent<'_>;
}
```

The same list feeds three things, so none can fall behind another: the gallery draws it, the laws
of section 4 run over it, and the picture gate screenshots it. A state missing from `states()` is
missing from all three, which a reviewer sees as a missing heading in the gallery.

**The pictures checked in the gate.** The e2e harness opens the gallery at 390 × 844 (a phone) and
at 1280 × 800, and takes one picture per `(component, state)` at device scale 1. The pictures are
checked in under `web/e2e/gallery/`, and the gate fails when a drawn picture differs from its file
by more than a small share of its pixels. A change that alters a component's look updates its
pictures in the same pull request, so the diff shows the look change beside the code.

**The test of reuse is a new application.** No rule above proves reuse. Building a second
application from the catalogue alone does: section 7.

## 4. Laws

### What every component must have a property test for

Each runs over every state in `Catalogued::states()`, and over random states and events where the
component's types allow (proptest, as `tests/laws.rs` does today).

1. **Idempotent draw.** A second view of one `(σ, λ)` paints no patch (`draw_is_idempotent`).
2. **Events closed.** Every handler in the view yields an event `step` takes (`events_are_taken`).
3. **Thumb size.** Every node that takes a touch carries `tap`, whose rule is `min-height: var(--tap)`
   (`thumb_size`).
4. **Every press answers.** Each press either tells the owner something or changes what is drawn
   (`presses_answer`).
5. **A mark does not move.** For a component lent a `Mark`, its view under each of `Quiet`,
   `StillTrying` and `Refused` has the same elements in the same order with the same keys; only text,
   the label and the `refused` class differ. This is the Still gate's premise, stated per component
   instead of hoped for per page. New.
6. **The role's law.** Each component that takes a role keeps its role's law: `required_is_lit_once`
   for a choice, `expanded_is_the_fold` for a disclosure, `menu_holds_its_items` for an action sheet,
   `field_is_named_and_said` for a field. New components add theirs (a list's empty and loading
   states are each one `status` region with words; a confirm names its destructive action in its
   own button).
7. **Reset is the start.** `reset` gives the state `Default` gives, and stepping from it draws the
   gallery's first state. New, one line per component.

### What follows by construction from the Part form

- **Routing.** An event for one field of a product steps that field alone, and a sum steps only the
  variant it is in. The derive writes this; `clocked-derive`'s own tests prove it once for all
  components.
- **Laws 1 to 4 of a product.** A product's view is the record of its fields' views, each mapped by
  one injective variant, so a product whose fields pass laws 1 to 4 passes them. A page built from
  components needs no law test of its own for these.
- **The lens laws for the component state.** `ui` is a `Set` field: put-get, get-put and put-put
  hold for `Set` once, in `viewtree` (law L of `one-machine.md`).
- **No write from a component.** A component's `Out` is a decision; only the page's act turns it
  into an `Update`. A component cannot reach the replica, which `page.rs` already makes
  unwritable (its `compile_fail` test), so law G and law H hold for any page of components.
- **No standing of its own.** A component lent a `Mark` has no field in which to keep "sending" or
  "refused", so it cannot disagree with `Known`.

## 5. What goes

In `crates/components`:

- `component.rs`, the trait `Component`: every implementor moves to `Part + View` (section 1).
- `Button::new`, `Choice::new`, `Toggle::new`, `Checkbox::new`, `Field::new`, `Sheet::new`: the
  props they build become each component's `Lent` struct, filled by the owner's getter.
- `PlacedChoice` and `PlacedToggle`: each is its event twin with a link in place of a handler. They
  become one `Choice` and one `Toggle` whose options carry a `Target`: an event, or a place in the
  address (`Href`). One component, one law, one set of gallery pictures for each.
- `Sheet::drawn(flip, body)` beside `Component::view` (which draws a sheet with no body): one view,
  with the body as a slot `Sheet<B>`.
- `sheet::OVER_MS`: moves to `components::motion`.
- `layers::LayerId(&'static str)` beside `stack::Named`: two ways to name a layer. The layers are
  keyed by the application's `Named` type, and `LayerId` goes.
- `Fold::of_open(bool)`: a conversion from a saved flag. The stored flag migrates to `Fold` with the
  restore shelf, and the function goes.

In `crates/viewtree`:

- `kit::para`, `kit::button`, `kit::disclosure`: a class from the caller, and `kit::disclosure`
  duplicates `components::Disclosure`. They become `Label`, `Button` and `Disclosure`.
  (`kit::Reading` stays: it is a reading, not a drawing.)
- `gap::Mark::{row_class, secondary, press}`: the drawing of a mark moves into the components lent
  one (`ActionRow` first). `Mark::of` stays, as the one reading.

In the example (`crates/prosopon-example`):

- `row.rs` `toward`: a hand-drawn button with `Attr::Disabled`, no `tap`, no gesture. It becomes
  `Button` with `Availability::Unavailable("Already at the top")`, which says why.
- `task.rs` `Task::view`: a hand-built row with a mark. It becomes `ActionRow`.
- `page.rs` `view`: `para` and `button` from the kit, and `Section`s with classes. They become
  `Label`, `Button` and `Card`; `offline_line` becomes the `Notice` component in its pinned place.

Each deletion lands in the stage that adds its replacement, with every use moved in the same pull
request.

## 6. The next components, most repeated first

Filled from the measurement.

## 7. The reuse test, as a plan

**The application.** A recipe box: `crates/prosopon-recipes` and `web/src/recipes`, beside the
tasks example. Recipes shared through a Prodrome store, so every standing of section 1 is reachable,
and ordinary enough that nobody needs this project's vocabulary to use it. It is built only from
components. Every part it must draw by hand is a missing component, and is listed in its README as
such until a stage adds it. The application's own Rust holds `State`, `Act`, the lent getters and
the fold of outputs, and no `view!`, no `el(..)`, no `Attr::Class`.

**Its pages, at phone width.**

1. *Recipes.* A search field at the top. Below it, a row of tag chips (Breakfast, Dinner, Quick),
   any number lit. Below them, the recipes as cards, each with its title, its time and its tags. A
   loading state while the store has not answered; "No recipes yet" with an Add press when there are
   none; "Nothing matches Quick and Breakfast" with a Clear press when the filter hides all. A
   floating Add press at the bottom right.
2. *Recipe.* The title, a menu press ("…", named "More") that opens an action sheet: Edit, Share,
   Delete (destructive). Ingredients as a checklist the cook ticks while cooking (kept on the device,
   not shared). Steps as numbered rows. Delete asks once in a confirm ("Delete this recipe? It goes
   for everyone who shares the box.") and then leaves at once with "Removed. Undo" for 5 s.
3. *Add or edit,* in a sheet: a title field, a time field, a choice of course, tag chips, and the
   ingredients as rows, each with a field and a remove press, and an Add ingredient press below
   them. Save is unavailable, with words, until there is a title.

**The parts it needs.**

| Part | Pages | Component today |
|---|---|---|
| search field | Recipes | `Field` (`Kind::Search`) |
| chip row, many lit | Recipes, Add | none (a `Choice` is one of a few) |
| card with a title and a body slot | Recipes | none |
| list with loading and empty states | Recipes, Recipe | none |
| row with a press and a mark | Recipe, Add | none (`task.rs` by hand) |
| checklist row | Recipe | `Checkbox` inside a row: none as a row |
| numbered row | Recipe | none |
| menu press and its sheet | Recipe | `ActionSheet` |
| confirm | Recipe | none |
| toast with Undo | Recipe | the host's toast; no component |
| floating press | Recipes | none |
| sheet with a body | Add | `Sheet`, slot to come |
| field (line, number) | Add | `Field` |
| choice of a few | Add | `Choice` |
| button that says why it is unavailable | Add | `Button` |
| notice pinned to the bottom | every page | `offline_line`, to become `Notice` |

**What counts as a pass.** The application has no `view!` and no class in its own code; its pages
draw at phone width with nothing clipped, overlapping or under 44 px to tap; and its line count is
the state, the acts and the getters, which the stage reports beside the example's.

## 8. Stages after this paper

Each is one pull request of about 100 steps.

1. **The form and the gallery.** `Component` goes, and the existing components move to
   `Part + View` with `Lent` structs; `Catalogued`, `Update::step`, `tokens.css` with defaults and
   `components::motion`; the gallery page; laws 1 to 7 over `Catalogued::states()`; the picture
   gate at phone and wide width. The placed twins merge. The example moves to the new form in the
   same pull request.
2. **The reuse application.** The recipe box, built from what stage 1 has. Each part it cannot build
   is drawn in a marked placeholder ("missing: chip row") rather than by hand, and listed. This
   stage's output is the ordered list of missing components, checked against section 6.
3. **One component per stage, most repeated first** (section 6): the component, its `states()`, its
   laws, its gallery pictures, and every hand-drawn instance in the example and the recipe box
   replaced in the same pull request, the placeholder deleted. The application that measured its
   hand-built parts takes the new pin in its own pull request, with every use moved.

## The five questions, for the library

1. **Meaning.** A component is a Mealy machine with a view over a lent reading:
   `step : σ × λ × E → σ × [O]`, `view : σ × λ → Node E`. A page is the root of a product of them,
   whose state is one view part of the page's state.
2. **Already there.** The form is `clocked::Part` with `viewtree::View`; the product, the sum and
   the routing are `#[derive(Part, Views)]`; the keyed list is `clocked::Keyed`; the lens is a
   `Set` field of `#[derive(Parts)]`; the standings are `Known`, `Gap` and `Mark`; motion is
   `Settle`; the laws are `laws.rs`. New: `Catalogued` (one list for gallery, laws and pictures),
   `Update::step` (one function), `tokens.css` defaults and `components::motion`.
3. **Law.** Laws 1 to 7, over `Catalogued::states()`; of them, laws 1 to 4 hold for any product by
   construction, so pages need none. Law 5 (a mark does not move) makes the Still gate hold for any
   page of components.
4. **By construction.** A component cannot keep a standing of its own (it is lent a `Mark`),
   cannot write (its `Out` is a decision), cannot take a class (it has no parameter for one), and
   cannot have a state that is not drawn and tested (one list feeds both).
5. **What goes.** `Component`, the six `new` constructors, `PlacedChoice`, `PlacedToggle`,
   `Sheet::drawn`, `LayerId`, `Fold::of_open`, `kit::{para, button, disclosure}`, `Mark`'s three
   drawing methods, and the example's hand-drawn rows and buttons (section 5).

### Two simplicities

For the person: fewer things to notice. Every list says loading and empty the same way, every row
shows a refusal in the same place in the same words, every destructive act asks the same way, and
on its way is never shown. For the code: one form of part in place of three, no class parameters,
and one list per component in place of a gallery, a test and a picture set kept apart. The cost in
code is the nested `Out` sums a page folds; stage 2 measures it, and if it is worse than the
hand-written views it replaces, the derive gains a flattening of outputs before stage 3 goes on.
