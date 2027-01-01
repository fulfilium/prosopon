# Components: one kind of thing, a few lawful structures, and plain functions on top

Status: plan, no code. Written against Prosopon `master` at #71 (`8583dec`). It designs the
library `crates/components` as a whole, not one component. The code in it is illustrative and is
not compiled.

**The question.** Applications built on Prosopon still draw most of their interface by hand: cards,
rows with actions, lists, chips, notices, confirms, empty and loading states, menus. They do so
although `crates/components` exists. This paper asks why, and what the library must be so that a
second application is built from it and draws nothing by hand.

**The short answer.** Today a page author meets several things of different shapes:

- three notions of "a part": `components::Component`, `clocked::Part` with `viewtree::View`, and
  `viewtree::state::Part`;
- a page trait with seven items;
- helpers that take a class (`viewtree::kit` and `gap::Mark`'s drawing methods).

So a page that only shows two server readings still declares a model, a message type, an update
and a sum per question. A row with an action can be made four ways, so it is written by hand.

This paper keeps one kind of thing, a part (§1). It builds the library in two layers, each with its
own rule for what gets in (§2):

- **Inside**, for library authors: a few lawful structures, generic and composed by optics (§3).
- **Surface**, for page authors: plain functions (§4) and small libraries of them (§6).

The look moves to tokens. A gallery draws, tests and pictures every piece in every state from one
list. The agent's brief is the repository's one generated catalogue (#71), which
`cargo run -p catalogue` prints, extended for the surface (§5).

The paper is read through three lenses: the denotational designer (what it means), the algebraist
(which structure, the weakest that works, and its laws), and the Elm designer (the commonest thing
is the least code, state only where forced, impossible states unwritable).

**Who writes the pages: agents.** The page authors are agents, and a person reviews each page. So
a steeper first read, optic words and generic signatures are not costs here. No structure is
weakened to look simpler to a person. Two things replace "easy to learn":

- **Agent use, measured** (§10). Agents add code rather than reuse a local library, and they skip
  an outline that is only offered. So the library is judged by what a fresh agent session builds
  with it, not by what it is assumed to do.
- **A page reads as its content.** The reviewer reads the page and the laws, so a page is short
  and declarative, and each structure has one stated meaning and one law.

## 1. The one kind: a part

A part over a state `S` is a pair of functions over what the page knows of `S`:

```
Known S      each field's value, the heads it was read at, and own writes
Act          what the person and the world do

act  : Known S × Act → Update S      Update S: the monoid of events on S (none, then)
view : Known S → Node Act
```

A part is the meaning this plan builds on, not a type to write today. Write a `Program`, and write a
`viewtree::page::Page` only for a page that writes parts kept in a Prodrome store and has the
runtime send each write and show where it stands, as the recipe box does: that second form is an
experiment and may change ([one-circuit.md](one-circuit.md)).

A part is `viewtree::page::Page` without its runner items: `init`, `Flags` and `Effect` belong to the
root that runs a part, and `now` is a reading of `Known`. A page is a part at the root. A row, a
sheet and a whole route table are parts too. There is no second kind, so no question of "how a
component and a page fit together" arises.

Three facts from `docs/one-circuit.md` carry through:

- `view` is a function: the same `Known` draws the same nodes.
- An `Update` is the only way a part changes state. A part cannot reach the replica.
- **Where a value lives is a property of the state, decided by the optic.** View (gone on close),
  device, or shared through the store is the field's `#[place(..)]`. A sheet's open-or-closed is
  placed `view`, a draft `device`, a book `shared`. The same part serves all three.

### Its states, decided once

A part that writes something the person cares about does not decide, page by page, what each
standing of that write looks like. Its field in `Known` reads the standing (`mark`, a
`gap::Mark`). The structure that embeds the part draws it (§3.4), so no leaf and no page
handles it. At phone width (390 pt) the person sees:

| State | What the person sees | Shown or hidden |
|---|---|---|
| before | the row, its title, its secondary line, its one press | shown |
| just tapped (under 100 ms) | the row in its new standing ("Done" for "Open"); the press reads "Undo" | shown, the same picture as done |
| on its way | nothing new; the row in place is the answer | hidden for 10 s, then, if the device lacks it too, "Not saved yet. Still trying." on a second line |
| the store out of reach | nothing on the row; one line pinned to the foot of the page: "Offline. Your changes are kept on this device and go when the connection is back.", or "Offline. Your changes go when the connection is back. Keep this page open until then." when the device has not reported every write | hidden on the row, one line per page |
| the store refuses all that is sent | nothing on the row at first; the store's words, on one line pinned to the foot of the page, while a write waits. After 10 s the row says "Not saved yet. Still trying.", because the page goes on asking | one line per page |
| refused | the store's words in place of the secondary line, whole, wrapping if long, so the row grows downward and its title and press stay; the press keeps its label and sends the same act | shown |
| done | the same as just tapped | shown |
| undone | an act that removes a row is followed by a toast at the foot, "Removed. Undo", for 5 s; a change in place has its own press as its undo | shown only where the act removes |

So for nearly every act the person sees one thing: the tap took. Only a refusal or a loss speaks.
"Still trying" comes unasked and takes one line in place of the facts, so a row with one line of
facts does not move under a person who is reading. A row without facts grows by the line. A refusal answers the person's own write and is read whole, so it may push the rows
under it down.

**Motion** is the browser's. A view says what is there, and the CSS says how it comes and goes: a part that is drawn
enters, and a sheet that is gone leaves as a picture that nothing can press (`leaving.ts`). A row that is gone goes at once. A mark that a page draws on a canvas
keeps a `Settle`, a closed form of the instant and the last `set` (`design-circuits.md` §5), so a late frame or none leaves
the same picture. The times are tokens, and under reduced motion a movement takes none.

## 2. Inside and surface: the admission rule

| | Inside (library authors) | Surface (page authors) |
|---|---|---|
| what | a few lawful structures: an optic family, monoids, an applicative | plain functions with concrete argument types |
| generic in | the caller's state and acts | as little as the call allows; an optic accessor where state is embedded |
| admitted on | its laws, with no count of uses | frequency: the same shape in three or more places (§9) |
| judged by | what wrong page it makes fail to compile | the shortest call for the common case, and agent use (§10) |

**The rule.** Each layer must earn its place through the other:

- A surface function must be *defined as an expression of the inside*. Then it has a meaning, and
  it inherits the inside's laws.
- An inside structure must make at least one common surface call shorter, or delete hand-made code.
- Anything that passes neither test is not added.

**Why both layers.** Helpers extracted from three call sites drift into near-duplicates with
flags. A lawful structure (a monoid, an applicative, an optic) is found, not extracted. There are
few of them, they are the same in every library, and they compose with no glue.

Plain functions keep the common call shortest and make a page read as its content. The weakest
structure that does the job is preferred, because the weaker it is, the more the library knows
without running anything (§6).

**Constraint by construction beats convention.** A type that admits only right pages guides an
agent better than a rule in a brief. Where a structure and a convention would both do, the paper
takes the structure that makes the wrong page fail to compile, and names that page (§3.6).

**Reuse by parametricity.** An inside function generic in the caller's `S` and `A` cannot look at
them. So "names no application type" is a fact the compiler checks, not a review rule. The laws of
an operation also give the laws of every composition (§3.5).

## 3. Inside: the structures

### 3.1 One optic family

Embedding goes through one family of optics:

- **lens**: a product's field;
- **prism**: a sum's case;
- **traversal**: a keyed collection.

They compose with each other by plain composition: a lens then a prism is an affine optic, and a
traversal then a lens is a traversal. One function embeds a part through any of them:

```rust
fn over<O: Optic<T, S>>(optic: O, part: Part<S, A>) -> Part<T, O::Acts<A>>;
// view: draw the part at each focus O finds in Known T, acts tagged by O (a key for a traversal)
// act:  route an act back through O, run the part's act on that focus, lift its Update by O
```

| Optic | Operation it gives | Already in `viewtree` | Missing |
|---|---|---|---|
| lens | **focus**: a part used inside a larger state | `Field<S>` (`get` gives the `KnownPart`, `put`), `Update::over`, one per field from the `Parts` derive | the act injection beside it, as part of `over` |
| prism | **choice**: one of several parts is present | the sum arm of `#[derive(Part)]` (circuits only) | a prism on page state: `preview` (the case, if present) and `review` (build that case) |
| traversal | **each**: one part per keyed item | `clocked::Keyed`, `Kids::Keyed`, `mark(key, now)` | a traversal joining the three, whose items are rows (`El::rows`), so the page stays still |

**Focus** replaces, in an application:

- the `lift` it writes per child;
- the per-page `Msg` wrapper enum;
- every forwarding arm, `Child(m) => child::update(m).map(Child)`.

**Choice** holds a sum in a field (`enum Open { Shut, Adding(Draft) }`), never a flag beside an
option. It covers a sheet, a tab, an empty state and a disclosure. **A route is a choice over
pages.** The URL parses into the route sum once, at the edge (`Application::url_changed`).

**Each** replaces the hand-made `rows.iter().enumerate().map(..)` with an index for its key. An
index moves when a row above it goes, and a key does not.

The Elm-style `Config { to_msg, get, set }` record is an optic written out by hand. So a caller
passes the optic, and the `Parts` derive gives each field a one-word accessor (`State::sheet`). A
page author writes a name, not a lens.

### 3.2 Two monoids: layout and layers

- **Product and layout.** Two parts side by side have the product state (the `Parts` derive), the
  sum of acts, and a layout of the views. A run of keyed views is a monoid (`Layout`, with `empty`
  as the unit, and an absent view as nothing). `column`, `row`, `stack`, `tiles` and `wide_tiles` each take a run
  and give one view, spaced by tokens. Its parts have names and are not rows (`El::named`), so a box
  under a list never makes the list's news wait. So empty, absent and nesting need no cases. `tiles` holds small cells and `wide_tiles` cells of at least 21rem, for
  things that are read. `rows` is a list, and `rows(parts).first(n, fold, flip)` is that list with the
  rows after the first `n` behind a line that says how many there are. Missing: the
  named layouts.
- **Layers.** A sheet, an action sheet, a confirm and a toast sit over the page. `layers` is a
  monoid: `[]` is the unit, and `a ++ b` puts `b` over `a`. Escape and the scrim close the top
  layer, and focus returns to its opener (`layers::Opener`). A sheet at the head of the window
  leaves the bar and what stands at the foot free to press and to Tab to, and is still the one top
  layer: what is free is read from its edge, and the stack does not know it. The bar of a whole app
  (`Topline`) opens such a sheet from its middle, and from the sentence that comes by itself under it. Each layer's open-or-closed is a
  prism's case in the state, so the stack is a reading of the state. Today there are two
  (`components::Layers` and `components::stack::Stack`); one goes (§8).
- **Identity and map**: `id` draws and takes nothing, and `map` renames acts. `Node::map` and
  `Update::none` already are these.

### 3.3 One applicative: readings

`kit::Reading<T>` (`Loading | Error | Val`) already has `map` and `both`, a pairwise zip. That is
an applicative with no name. It stays applicative, not monadic. Then the set of questions a page
asks is known from the expression alone, so subscriptions, retry, loading and "behind" are derived,
not written.

A question that depends on an answer is a separate, named and rarer operation,
`read_after(r, |a| question)`. A page that uses it says so, and the library knows it waits twice.

### 3.4 `Known` lifts, and the structure draws the gap

Each optic carries `Known` along:

- a lens narrows it to the field;
- a prism gives the present case's;
- a traversal indexes it by key.

So the structure that embeds a part is the one place that reads that part's standings. The traversal draws
each row's mark, `over` a lens draws a field's mark, and the root draws the one pinned "kept here"
line. A leaf takes plain data and never sees a `Standing`.

### 3.5 Laws, and the theorem that makes composition safe

All instance laws live as property tests in one place, `crates/components/src/laws.rs`, which
already holds the start (§7).

| Structure | Laws |
|---|---|
| lens | put-get, get-put, put-put (law L of `one-circuit.md`) |
| prism | `preview(review a) = Some a`; if `preview s = Some a` then `review a = s` |
| traversal | identity and composition; reordering other keys leaves a row's nodes and element identity unchanged (stillness) |
| `over` | view and act commute with the optic: `view(over o p) = map o ∘ view p ∘ focus o`, and the same for `act` through `Update::over` |
| layout, layers | associative, with unit `empty` / `[]`, the same nodes in the same order |
| reading | functor and applicative laws: `zip` is associative up to reassociation, `read(())` is its unit |
| choice | exactly one case is drawn for every state |
| `Known` lift | the standings a part sees through any optic are its own field's, and no other |

**The composition theorem.** Suppose the gap laws (G), the cause laws (C, H) and stillness hold for
parts `p` and `q`. Then they hold for `over o p`, `p × q`, `layers(l, p)` and `zip`. The proof:

- each structure's `act` is `Update::over` of its parts' acts, and `over` is a monoid
  homomorphism (law M);
- disjoint fields commute (law C);
- each lift of `Known` is a projection.

The test is a property over random trees of structures, of depth up to 4, with the gallery's parts
as leaves. A page built only from these over tested parts needs no gap, cause or stillness test of
its own.

### 3.6 The wrong page each structure refuses, and the error that says why

| Structure | The wrong page that does not compile | Where a failed bound names the missing piece | Status |
|---|---|---|---|
| parametric part (`Part<S, A>` with no app type) | a library piece that matches on an application's act or reads its state | the piece's own signature (the compiler says "expected type parameter `A`") | the type alone; no attribute |
| lens, through `over` | the part's value passed where the way into it goes | `#[diagnostic::on_unimplemented]` on `Optic`: "`Sheet` is not an optic" and the fix, `Via::<State, StateSheet>::new()` | built, case `optic.rs` |
| prism (choice) | an open flag beside an option, a route drawn without parsing | on `Prism`: "`Adding` is not a prism"; hold the open-or-closed state as an enum case and implement `Prism` for it | built, case `prism.rs` |
| traversal (each) | a list keyed by index | on `Entries`: "`Vec<Book>` has no key for its entries"; hold the rows in a `BTreeMap` or implement `Entries` with the row's id | built, case `keyed.rs` |
| reading applicative | a reading page that asks a question its expression does not show | on `Question`: "`&str` is not a `Question`", and `question!` as the fix | built, case `question.rs` |
| reading applicative | a dependent question without `read_after` | a `Reading<T>` is not a `T`; the signature of `read_after` | the type alone; no attribute |
| layout and layers monoids | a page that places a layer inside its body, or a sheet with no layer under it | `shell::sheet` returns `Layer<A>`, which only `layers` accepts: "a `Layer` goes in `layers(..)`, not in a `column`" | moves to stage 11 (the stage that adds `Layer<A>`) |
| forms: a product with `validate` | a submit that fires on an invalid draft | `submit` takes `Valid`, which only `validate` makes | moves to stage 11 (the stage that adds `validate` and `submit`) |

The replica is private to `Page`, and writing it does not compile (E0616, the `compile_fail`
doctest in `page.rs`). That is the type alone and a different fact from the lens row, so the
doctest stays.

Each diagnostic text is part of the piece and is tested: a `trybuild` case per row that has an
attribute compiles the wrong page and checks that the error names the missing piece. The test of §10 counts compile
round-trips, so an error that does not lead an agent to the fix shows up as a number.

## 4. Surface: a leaf is a function unless it must hold state

Most leaves hold no state of their own. Each is a plain function from data to nodes, and the
caller's state is the only state:

```rust
label(words) -> Node<A>
button("Add", Act::Add) -> Node<A>
button_unavailable("Add", "Name the book first") -> Node<A>       // says why, no handler
button_waiting("Waiting for the microphone") -> Node<A>          // says that it waits, no handler
toggle("Read", book.read, Act::Flip(id)) -> Node<A>
choice(&COURSES, chosen, Act::Course) -> Node<A>
field(Line, "Title", &draft.title, Act::Title) -> Node<A>
item(Title::new(&book.title).facts([book.standing.words()])).press("Read", Act::Flip(id)) -> Item<A>
```

Each is defined inside as a node with tokens and no state: the identity structure over a leaf. So
it passes the admission rule as the shortest call for the commonest piece.

**A piece holds state only when the application does not care about it**: open or closed, focus, a
press in flight. The caller still owns it, in a field placed `view`. The page passes that
field's one-word accessor, and the library embeds through it with `over`:

```rust
shell::sheet(State::sheet, body)        // the sheet's open-or-closed lives in State::sheet
```

The page writes no act arm, no `Config` and no `lift`. An optic accessor at the surface is not
avoided: the derive names it, so it costs one word, and it is the thing that makes a wrong
embedding fail to compile.

### Sorting today's components

| Item | Holds state the app does not care about? | Kind it should be | Kind it is today |
|---|---|---|---|
| `Label`, `Button`, `Checkbox`, `Field` | no | function | `Component` with `State = ()`: **Mealy for nothing** |
| `Toggle` + `PlacedToggle`, `Choice` + `PlacedChoice` | no | one function each; the target is an act or a link | four `Component`s: **Mealy for nothing** |
| `ActionSheet` | none beyond its sheet | function giving a sheet's body | `Component`: Mealy for nothing |
| `Inset`, `Share` | no | values | values |
| `Settle`, `Seat` | yes: motion, a key | stateful leaves, embedded by `over` | circuits: right |
| `Fold`, `Folds` | yes: open or closed | a prism's case, keyed for `Folds` | a `clocked::Part`: close |
| `Disclosure` | its `Fold` | structure: `disclosure(State::x, header, body: Node<A>)` | a leaf taking `Vec<Node<Never>>`: **wrong kind** |
| `Sheet` | its `Fold` | structure: a layer over a body | a value whose `drawn(flip, body)` draws the layer: right |
| `Topline` | the `Fold` of its panel | structure: a function from a page to the page under the app's bar | a value whose `over(place, shell, inside)` draws both, and whose `alone(bar, inside)` draws the bar without a page: right |
| `Layers` | the layer order | the layers monoid | a structure over parts: right |
| `Stack` | the layer order, kept by the browser | the same monoid | a stack of names; the page draws each name by hand: **wrong kind**, and a second `Layers` |

So seven components carry a state and an event type they do not need, one structure is written
as a leaf, and there are two layer stacks. The measure agrees: every component an application uses
has `State = ()`. So every piece whose state the application need not care about can be a plain function from data to nodes.

### The stated cost, per case

The authors are agents, so the cost counted is compile round-trips and send-backs, not a first
read. Each case's cost is held down by the diagnostic of §3.6.

| Case | Surface | Cost |
|---|---|---|
| stateless leaf | a function of data and an act | none |
| stateful leaf (sheet, disclosure) | one field placed `view`, and its accessor passed | one field in `State`; a missing field is named by the `Optic` diagnostic |
| a list with marks | `lists::list` | a missing key is named by the `Keyed` diagnostic |
| a reading page | `reads::page` | a dependent question needs `read_after`, written out |
| a new structure | not on the surface | library authors write the diagnostics and their `trybuild` cases |

## 5. What makes a piece reusable

- **No application type in any signature.** This is checked by parametricity (§2). The crate's
  dependencies (`clocked`, `scene`, `partnames`, `serde`, `ts-rs`) name no application crate.
- **Tokens for the look, not classes chosen by the caller.** The caller says what a piece says and
  what it is for (`Tone::Destructive`), never a class. A class a part writes carries the library's name (`prosopon-item`),
  put there by the type of the part's element: `partnames`, which the crates of parts write with, makes no other, and only the
  words that a page gives a part for its own rules (`el_for`) stay plain. So no plain word of a page reaches a part. The parts that the browser's side draws (`toast.ts`, `tiles.ts`, `film.ts`) name their classes with `names.ts`, which no type demands. Today `kit::{button, disclosure}` and
  `Mark::{row_class, secondary, press}` take a class, which leaks one page's look into the next.
  The look is one value, `components::look::Look`, and `look::tokens_css` writes the custom properties that
  `components.css` reads from it (`docs/look.md`), for the system's theme or the one that `data-theme` on the root names. `web/src/prosopon/tokens.css` is the default look, `look::PLAIN`:

| Kind | Tokens |
|---|---|
| grounds | `--ground`, `--raised`, `--sheet`, `--fill`, `--chosen`, `--scrim` |
| words | `--ink`, `--note`, `--heading`, `--act`, `--on-main`, `--danger` |
| the main act, lines | `--main`, `--main-held`; `--rule`, `--edge` |
| type, each a whole `font` | `--t-title`, `--t-layer`, `--t-heading`, `--t-when` (each with a `-tracking`, a `-case` and a `-variant`), `--t-item`, `--t-read`, `--t-control`, `--t-strong`, `--t-note`, `--t-code` |
| space | `--s-near`, `--s-with`, `--s-apart`, `--s-section`, `--gutter` (a page's and a sheet's sides), `--tap` (44 px), `--hang` (how far what is said of an item stands in from its title) |
| lists | `--group` and `--group-inset`, the ground of a list and how far its words stand in from its edge |
| marks | `--mark-size` and `--mark-corner`, the mark between two facts; `--heading-rule` and `--row-rule`, the `content` of the rule under a section's title and between two rows, where `none` draws no rule |
| shape, layer | `--r-control`, `--r-sheet`, `--r-bubble`, `--r-round`, `--z-foot`, `--z-sheet`, `--z-toast` |
| motion | `--m-answer` (120 ms), `--m-leave` (180 ms), `--m-enter` (270 ms), `--m-toast` (5 s); `--c-enter`, `--c-leave` |

  A new application links the two files and draws correctly with no stylesheet of its own. One that wants its own look
  writes its `tokens.css` from its own `Look`, and puts the files of the look's typefaces beside it: the file names them.
  One whose Typst documents import `/look.typ` writes that from the same `Look` with `look::tokens_typ`, or they get the
  colours of `look::PLAIN`.
  `web/looks/warm/` is `look::WARM` with its three, which the flake gives as `looks.warm`. Durations are Rust constants in `components::motion`. The contract test
  writes the whole file, as `contract.rs` writes the wire types.

- **A catalogue: the README and a gallery.** The README gives each piece one line in the person's
  words. The gallery (`crates/prosopon-gallery`, `web/src/gallery`) draws every piece in every
  state, each headed by its name and state. Each module provides that list once, as a value:

```rust
pub struct Catalogued { pub piece: &'static str, pub state: &'static str, pub node: Node<Heard> }
pub fn catalogue() -> Vec<Catalogued>;
```

  The gallery draws the list, the laws run over it, and the picture gate screenshots it at
  390 × 844 and 1280 × 800, with the pictures checked in under `web/e2e/gallery/`. A missing state
  is missing from all three. The same page at `?sheets` opens each sheet of the list over a page to write on, and
  `web/e2e/sheets.test.ts` holds every one of them, at the edge it stands at, to the same rules.

- **The catalogue: the interface to the agent.** It is computed from the sources by the
  generator of #71, `crates/catalogue` (`syn` and `prettyplease`, stable Rust, deterministic).
  `cargo run -p catalogue` prints it and `nix build .#catalogue` gives it as a file. No copy is
  checked in, so none can be stale, and CI fails when the sources break one of the generator's
  rules. There is one catalogue, not a second one for agents. It goes whole into every page brief
  and is not offered as a tool, because an offered outline goes unread.
  - *What #71 gives.* Every public item of the listed crates under the module a user names it by.
  - *What is printed whole.* A page is written with `components`, `viewtree`, `prosopon` and
    `prosopon-store`: each item of these has its signature line and the first sentence of its doc,
    and each enum its variants' fields. The other listed crates are subjects of their own, which a
    page reads about when it uses one: the catalogue prints their items by name, one line a module,
    and `cargo run -p catalogue -- <crate>` prints any listed crate whole. Which crate prints how
    is one column of the list in `crates/catalogue/src/catalogue.rs`.
  - *What the extension adds, for the surface.* Each entry of `components` gains three lines: its
    law (the one-line doc of its test in `laws.rs`), the wrong page it refuses (§3.6, the doc
    line of its `trybuild` case) and a worked call (its first doctest). After the crates come the
    worked pages, included from `crates/components/examples/`, which compile (the two of §6 and
    a list with a part shared through a store); then the recipe box's manifest, `main.ts` and
    module types, which is what an application needs to mount a page; then the ordered list of §12.
  - *The extension in #71's types.* `Line { signature, doc }` gains `law`, `refuses` and
    `example`, each an `Option<String>`. The reader of `laws.rs` and `tests/ui/` keys them by
    item name; it reads the `laws` module, which #71 leaves out of the list, without listing it.
    `Book::text` adds the examples and the order after the crates. A surface item without a law
    or a worked call is an error, as #71 makes any case it does not understand an error.
  - *Size.* #71's one check stays the cap: under `LIMIT` (120,000 bytes, about 30,000 tokens) where
    the text is built. The extension adds about 60 entries × 3 lines and the two pages, about 30,000
    bytes. The `components` part, with its extensions and the pages, has a second check in the same
    place: under 48,000 bytes (12,000 tokens). When this was written the catalogue was 96,700 bytes,
    so the stage that lands the extension (§11) must also show it under `LIMIT`. The room comes from
    the deletions of §8, which come first. #71 chose `syn` over rustdoc JSON because rustdoc JSON
    needs nightly and an unstable format, so the extension uses `syn` too.

- **The test of reuse is a new application** (§10).

## 6. Surface libraries, each on one structure

Above the structures sit small libraries, each a handful of functions that take the varying part
and return a part. A page is then an expression, not an impl with seven items. They use functions
and values, not traits with hooks. One trait stays, `Page`, because the host names one type at the
boundary (`export_page!`). It gets one blanket impl from a page expression.

A library is admitted when the measure shows its shape three or more times (§9). Its laws are those
of the structure it is defined on.

| Library | Defined on | What the structure lets it derive |
|---|---|---|
| `reads`: `read(q)`, `.map`, `.zip`, `page(readings, body)` | the reading applicative | the set of questions from the expression, so asking, subscribing, loading, "behind", refused and "Try again" are drawn the same on every reading page, with no hold or ask sum |
| `lists`: `list(items, empty, row)` | a traversal under a prism (the pile: loading, empty, rows) | still rows by key, one mark per row, one empty and one loading state, with no index and no flag |
| `forms`: `form(fields, validate, submit)` | a product of lenses, with `validate: fn(&Draft) -> Result<Valid, Words>` | the refusal under the field it names; submit unavailable with the words while `validate` refuses; one submit; cancel keeps the draft on the device |
| `shell`: `page(masthead, back, body)`, `sheet`, `confirm` | the layout and layers monoids, prisms for open-or-closed | one frame per page; one layer on top; Escape, scrim and focus return |
| `routes`: `routes(parse, table)` with `product(chrome, routes)` | a prism per route | exactly one page drawn, and every URL either parses or reaches the not-found page |

### The About page, twice

A page that shows two server readings, the store's status and today's count, and has no acts. The
measure finds this reads-only shape in 4 files. In the measured application it takes about 150
lines: a hold sum, an ask sum, a model, a message type, an update with an arm per reading, and the
view. Two thirds of that page's code is shape, not content. The application also has a
`trait View` with 9 methods and 3 consts for this shape, which this page does not use.

*The surface a page author writes*, with only read and view:

```rust
pub fn about() -> Page {
    reads::page(head("About"), read(Status).zip(read(TodayCount)), |(status, count)| column([
        label(&status.words),
        label(&format!("{count} today")),
    ]))
}
```

Its gate is in §13: about 106 lines of shape fall to 20 or fewer, with its 45 lines of content
unchanged.

*The inside expression it stands for:*

```rust
over(State::answers, pile(                       // a prism: loading | refused | value
    zip(ask(Status), ask(TodayCount)),           // the applicative: both questions known up front
    |(s, c)| layout::column([label(&s.words), label(&format!("{c} today"))]),
)) ++ layers::empty()
```

### What is compiled now

The two pages are compiled files in `crates/components/examples/` (`about.rs`, `keyed_list.rs`), and
the catalogue prints them with a third, `shared_list.rs`: a record kept by name and placed `shared`, a
write from an act, a removal that can be undone, a refusal on its row and a store of record the page
holds. They use master's names, which differ from the sketches here:

- the back of a page is `Back::Nowhere`, not `Back::None`;
- the About page is `page(head("About this office"), read(&A).zip(read(&B)), |&(a, b)| ..)` with `question!`
  naming each question; the frame draws the title, and the closure is a `fn` that gives the body as a `Node<Never>`;
- the keyed list has add and flip only. `forms::line`, `.remove` and `.acting` come
  with their pieces in stage 11, and the remove act with them.

### A keyed list with row acts, twice

The commonest composed shape the measure found, in 7 files. Each row has a press that changes it in
place and a remove that can be undone.

*Surface:*

```rust
#[derive(Parts)] #[store(Shelf<Books, Session, Server>)]
struct State { #[place(shared = "books")] books: Books, #[place(device)] draft: Set<String> }

enum Act { Draft(String), Add, Flip(BookId), Remove(BookId, Book) }

fn books() -> Page {
    shell::page("Reading", Back::None, column([
        forms::line("Add a book", |k| &k.draft.value, Act::Draft, Act::Add),
        lists::list(|k| &k.books, "No books yet. Add one above.", |book, id| {
            item(Title::new(&book.title).facts([book.standing.words()]))
                .press(book.standing.press(), Act::Flip(id))
                .remove(Act::Remove(id, book.clone()))
        }),
    ]))
    .acting(|k, act| match act {
        Act::Draft(t) => State::draft(t),
        Act::Add => State::books.write(Event::Add(k.draft.value.clone())).then(State::draft(String::new())),
        Act::Flip(id) => State::books.write(Event::Flip(id)),
        Act::Remove(id, book) => Update::undoable::<BooksField>("Removed.", [(Event::Remove(id), Event::Put(id, book))]),
    })
}
```

*Inside:*

```rust
layout::column([
    over(State::draft, field_part(Line, "Add a book")),
    over(State::books.pile(),                          // prism: loading | empty | rows
         over(State::books.each(), row_part)),         // traversal by BookId: still, one mark each
]) ++ layers::undo()            // layers monoid: "Removed. Undo" for 5 s, kept in shell::page's view field
```

The page holds no wrapper sum, no forwarding arm, no `Mark`, no loading flag, no "which is open"
flag and no class. Everything left is content: the state, the acts, the words and the row.

## 7. Laws

**Every piece has a property test for each of these**, over every entry of its `catalogue()` and
over random data where its types allow:

1. **Idempotent draw.** A second draw paints no patch (`draw_is_idempotent`).
2. **Events closed.** Every handler yields an act the caller takes (`events_are_taken`).
3. **Thumb size.** Every node that takes a touch carries `tap` (`thumb_size`).
4. **Every press answers** (`presses_answer`).
5. **The role's law.** `required_is_lit_once`, `expanded_is_the_fold`, `menu_holds_its_items` and
   `field_is_named_and_said` stay. A new piece adds its own: a pile's loading and empty states are
   each one `status` region with words, and a confirm names its destructive act on its button.
6. **A mark does not move.** For the structures that draw a gap, a row has the same elements in the
   same order with the same keys under `Quiet`, `StillTrying` and `Refused`. This is new.

**Every structure has its instance laws tested** in `laws.rs`, with the theorem of §3.5.

**What follows by construction:**

- A page of structures over tested parts satisfies G, C, H and stillness, by the theorem.
- Laws 1 to 4 hold for a composition when they hold for its parts, because a view is a layout of
  views, each mapped by one injective act map.
- A leaf cannot get a standing wrong, because it never sees a gap.
- A part writes only through the root. `page.rs` already makes the replica unwritable (its
  `compile_fail` test).
- Two layers cannot both claim to be open, because open-or-closed is a prism's case.

## 8. What goes

In `crates/components`:

- `component.rs`, the trait `Component`. `Label`, `Button`, `Toggle`, `Checkbox`, `Choice`,
  `Field` and `ActionSheet` become functions, and their `new` constructors, `Ev` and `Out` types
  go.
- `PlacedChoice` and `PlacedToggle`. Each merges into the same function, whose options carry an act
  or a link.
- `Sheet::drawn` beside `Sheet::view`, and `Disclosure`'s `Vec<Node<Never>>` body. Each becomes a
  structure taking `Node<A>`.
- `Stack` with `stack::Named` and `LayerId`, or `Layers`, whichever has fewer uses when its stage
  comes. The one kept holds parts, and `layers.ts` drives it.
- `Fold::of_open(bool)`. The stored flag migrates to `Fold`.
- `sheet::OVER_MS`, which moves to `components::motion`.

In `crates/viewtree`:

- `kit::{button, disclosure}`, which take a class.
- `gap::Mark::{row_class, secondary, press}`. Drawing moves into the traversal and `over`, and
  `Mark::of` stays.
- `Page`'s seven hand-written items in each page. `kit::Reading` stays, as the core of `reads`.

In the example (`crates/prosopon-example`):

- The index-keyed rows in `page.rs`, which become `lists::list`.
- `row.rs`'s hand-drawn `toward` button, which becomes `button_unavailable("Up", "Already at the
  top")`.
- `Task::view` and its `Mark` calls, which became `item` (done).
- `offline_line` in `view`, which the root draws.

In applications, after the pin moves: every `lift`, per-page `Msg` wrapper, forwarding arm and
"which is open" flag, and any trait whose methods describe a page shape.

Each deletion lands in the stage that adds its replacement (§11), with every use moved in the
same pull request.

## 9. The next components, most used first

These come from the step-1 measure of the first application (21 December 2026). This session reaches
only this repository, so the figures are the ones the reviewer relayed, not read from the report
itself.

**What the measure says about composition.**

- 828 of 4,822 lines of drawing code build a part by hand. The measure's handmade score is 0.83.
- Composition is 0.23 of page code: scaffold, `Msg` forwarding, "which is open" flags, list
  handling, layout and imports.
- On small pages composition is the larger cost, 0.66 to 0.82 of the page. It is a fixed frame of
  about 60 to 130 lines a page.

So the first thing to remove is the frame, not any one piece. The page expression of §6 (no
wrapper, no forwarding arm, no flag, no list handling) removes it. After `reads` (stage 0), stages
1, 4 and 5 (§11) land `over`, the pile and `shell::page` before any new piece.

**Pieces, in order of the files that need them.** The commonest call is the shortest. Each is a
surface function defined on a structure of §3.

| # | Piece (files; lines drawn by hand) | Surface call | Defined on | Today |
|---|---|---|---|---|
| 1 | legend or meta line (19; 70) | `Title::new(words).facts([fact, ..])` | a run of words under a title | **done**, as part of a title |
| 2 | list or pile with groups (14; 110) | `lists::list(items, empty, row)`; `lists::grouped(items, group_of, row)` | a traversal under the pile's prism; groups are a traversal of traversals | none |
| 3 | refused, waiting and empty marks (14; 54) | none on a row: the traversal and `over` draw them; alone: `notice(words, retry)` | the gap lifted through `Known` (§3.4); the pile's cases | `Mark`, by hand |
| 4 | page frame (13) | `shell::page(title, back, body)` | the layout monoid | none |
| 5 | button with busy state, tone and children (13; 58) | `button(words, act)`; `button(words, act).tone(Tone::Destructive)`; `button_with(nodes, act)` | a leaf; busy is the press's gap, drawn by `over`, never an argument | `Button` has its tone, and shows words or a drawing (`Shows`), so `button_with` is not added; busy is the host's mark |
| 6 | list row (12; 133) | `item(title).press(label, act)`; slots for a lead and a trail are left | a leaf, made a part by the traversal | **done**, with row 9 |
| 7 | section heading with a count (12; 88) | `section(words, body)` | layout; the heading level is always 2, under the page's title | **done**, without a count |
| 8 | reference link (12; 57) | `link(words, Route::Book(id))` | a route prism's `review`, so a link cannot name a route that does not parse | **done** in a `sentence`, with an address as a string where a route is wanted |
| 9 | card (9; 66) | `item(title).opens(go)`: the row and the card are one piece | a leaf, made a part by the traversal | **done**, with row 6 |
| 10 | chip row, many lit (8) | `chips(said, &lit, options, go)`, done | a leaf over a set | none |

**Needs the components cannot meet now**, and where each lands:

- busy state, tone and children on a button: row 5;
- a prompt on a choice: `choice` takes `Option<Chosen>`, and `None` shows the prompt;
- a number field: a `Number` case of the field's `Kind`;
- a row with slots: row 6;
- a list with groups: row 2;
- wait, refused and empty marks: row 3;
- an inline confirm, because an `ActionSheet` covers the page: `confirm_inline(words, act)`, held as a prism's
  case in the row's own state (a `view` field), not a layer;
- a fold over sibling children: `disclosure(State::x, header, body: Node<A>)` (§4), and `folds`
  as its keyed traversal;
- a menu with search: `menu(State::menu, items)`, a layer whose query is a `view` field and whose
  items are filtered by a function of it.

**Shapes in three or more places**, and the library each admits (§6):

| Shape | Places | Library |
|---|---|---|
| keyed list with row acts | 7 files | `lists` (§6, shown twice) |
| form with fields, submit, refusal and cancel | 5 files, 9 forms | `forms` |
| confirm or undo around an act | 4 | `shell::confirm`, `viewtree::state::Update::undoable`, and `Update::held` where the write has no inverse |
| reads only, of N readings | 4 | `reads` (§6, shown twice) |
| conversation | 3 | `conversation(items, row, composer)`, defined as `column([lists::list(..), forms::line(..)])` with the newest row kept in view (built as `talk`; `scroll.ts` keeps the end) |
| master and detail | 3 pairs | `routes`: a choice of the list page and the detail page, joined by `link` |

So every library of §6 clears the rule of three. `conversation` is admitted as one surface function
defined on two of them, not as a new structure.

## 10. The test: a fresh agent builds with the catalogue alone

The reuse test is run by an agent, because agents write the pages. It is the feedback loop for the
library's shape.

**What the fresh session gets.** A new Sonnet session, with no history and no other file, gets:

- the output of `cargo run -p catalogue` (§5), whole, with its surface extension, in the brief;
- a one-paragraph spec of the application or page;
- a checkout where it may add only an application crate and its `web/src/<name>` entry.

**The runs.**

1. *The second application*, the recipe box below.
2. *One real page of ours*, rebuilt from its spec: the About page, then a list page.

**What is measured, per run:**

| Measure | Target | Read from |
|---|---|---|
| parts drawn by hand that the catalogue has | 0 | `el(..)`, a class, a `Msg` wrapper or a forwarding arm in the session's code |
| lines that are not content | the About page under 15, a list page under 25 | lines other than words, readings, acts and state fields |
| compile round-trips | reported; a fall over runs is the aim | `cargo check` runs in the transcript |
| send-backs | reported | reviewer returns before the page is accepted |

**What a result does.** A catalogue piece the agent did not use, or used wrongly, is either
redesigned or described better in its catalogue entry. The run is repeated in the pull request that
changes it. A round-trip whose error did not name the fix gets a diagnostic (§3.6).

**The application.** A recipe box: `crates/prosopon-recipes` and `web/src/recipes`, beside the
tasks example. Its recipes are shared through a Prodrome store, so every standing of §1 is
reachable, and it is ordinary. Every part the session must draw by hand is a missing piece, listed
in its README until a stage adds it.

**Its pages, at phone width** (this paragraph is the session's spec):

1. *Recipes.* A search field, tag chips (Breakfast, Dinner, Quick) with any number lit, and the
   recipes as cards with title, time and tags. The pile shows loading; "No recipes yet" with an
   Add press; or "Nothing matches Quick and Breakfast" with a Clear press. Add beside the title.
   "More" at the end says how the device keeps the box and offers "Forget everything", which asks once.
2. *Recipe.* The title, and "More" opening an action sheet: Edit, Share, Delete (destructive). The
   ingredients as a checklist, and the steps as numbered rows. Delete asks once
   ("Delete this recipe? It goes for everyone who shares the box."), then leaves with "Removed.
   Undo" for 5 s.
3. *Add or edit,* in a sheet. Title and time fields, a choice of course, tag chips, and ingredient
   rows each with a remove press, and "Add ingredient". Save is unavailable, with words, until
   there is a title.

**What exists today for it:** `Field`, `Choice`, `Button` and `ActionSheet` as pieces; `Sheet` of
the wrong kind; `Checkbox` but no checklist row. There is nothing yet for the chip row, card,
numbered row, pile, marked row (`task.rs` draws one by hand), form, confirm, undo
toast, or route table and chrome. Stage 11 has added the chip row since, and `Body::Acting` is the page's one press.

**A pass:** the targets above, and nothing clipped, overlapping or under 44 px at phone width in
the gallery's picture gate run over its pages.

**Run 1: the recipe box (22 December 2026).**

| Measure | Target | Result |
|---|---|---|
| parts drawn by hand that the catalogue has | 0 | no `el(..)`; one class (`Row`'s), three bare `Div` wrappers, one `Msg` wrapper and the forwarding arms for the search, the form's `Heard` and `HostedPage` |
| lines that are not content, list page | under 25 | about 22, or 43 with the layout helpers; about 24 since stage 11 gave the layout steps and the chip row |
| compile round-trips | reported | 17 failed runs: 11 `cargo check`, 4 `clippy`, 1 test build, 1 `tsc` |
| send-backs | reported | 1, for this record and the root README |

The counts of lines were made by hand. The web half was not written from the catalogue alone: the
session read the example's `main.ts` and the web host's sources.

Missing pieces, most needed first (the card has since landed as `item`, §11):

1. Card (row 9 of §9).
2. Floating button (not in the table of §9). Done in stage 11: the page's main act, `shell::Body::Acting`. It stands beside the title, or under a title that is too long for that, and at the foot of a sheet.
3. Numbered rows (not in the table). Done in stage 11: `layout::numbered`.
4. An empty list's press (not in the table). Done in stage 11: `lists::Empty::Press`.
5. A store of record that a page hosts (not in the table). Done in stage 11.

The application also had to write two helpers:

- Three functions that turned a `Layout` back into a `Node` and lifted nodes into keyed layouts,
  and one that drew the chip row. Stage 11 replaced all of them: `column` and its siblings take a
  keyed run and give a `Node`, and `components::chips` is the chip row. The list page keeps one
  function of four lines, which names its tags for the two places that draw them.
- `Office` was written twice, once by each page. Done in stage 11: both take
  `prosopon_store::office::Office`.

**Run 2: one real page, "What the assistant remembers" (22 December 2026).** Short facts an assistant keeps about a
person, grouped by kind, each with "Forget" and an Undo, a refusal in the store's words, and a search. The page is not
kept; this is its record.

| Measure | Target | Result |
|---|---|---|
| parts drawn by hand that the catalogue has | 0 | no `el(..)`, no class, no bare wrapper; one `Msg` wrapper (the search's `Heard`) and the forwarding arms for the search and `HostedPage` |
| lines that are not content, list page | under 25 | about 59: 33 in the page and its declarations, 26 in `Writes`, `HostedPage` and the export; schema (47 lines of code) and shared part (41) apart |
| compile round-trips | reported | 7 failed runs: 4 `cargo build`, 1 `tsc`, 1 `clippy` and 1 test build that lacked `alsa` outside `nix develop` (run 1 had 17) |
| send-backs | reported | 0; the page was accepted as written |

The counts of lines were made by hand over a script's list of code lines. Of the schema's lines 21, and of the shared
part's 29, stand in the worked shared page with only the names changed. The page was written from the catalogue; for
the web entry the session also read `web/serve.mjs`, `web/tsconfig.json` and the recipe box's `index.html`.

No part was missing: the page put no "missing:" label. What it lacked, most needed first:

1. An offer to undo that follows the write: a refused write still says "Forgotten. Undo", and the toast covers the
   refusal's words for 5 s when the refused row is the last one.
2. Room under the toast: it takes none, so it covers the last row and its press even at the end of the scroll.
3. A refusal that is final: a refused item always offers "Try again".
4. A shared part for a map of records (the schema's body, `Part`, `Recorded`, `Folded`).
5. A `HostedPage` for a page whose only ask is one of its own writes.
6. A list that does not put the next row's press under the finger when a row leaves. The library already drops a press
   on a control that came or moved in the window in the last 500 ms, after the first drawing (`web/src/prosopon/stay.ts`), so such a row takes no
   second tap, and the catalogue says so.

At phone width the clear cross of a search field was under 44 px. Done: its target is 44 px square.

What was misread or not understood in the catalogue:

| The catalogue | What would have helped |
|---|---|
| the worked shared page imports `Value`, but its fields are `Vec::new()` | one field written and parsed, with the `Value` constructor |
| `Effect::Offer { words, label, ask }` | "the notice stands whether or not the store refuses the write" |
| the worked `HostedPage::reply` returns `None` | "an `Offer` comes back as `Reply::Answered { ask }`; return its act" |
| `item(..).draw(mark)` | "a refused row's press reads Try again" |
| `Computes::tab()` in the worked page, `Computes::server` listed | which one gives the page a loading state |
| "add the name to `names` and `assets` in `flake.nix`" | how to build and run a scene without the flake (`scripts/web-test.sh`), and an example `index.html` |

## 11. Stages after this paper

Each stage is one pull request of about 100 steps. **Build stage 0 first**: it is all the About
test of §13 needs. Each stage deletes, in the same pull request, the parts of §8 that it replaces,
and moves every use. After stage 0, what removes the per-page frame comes first (§9).
Stages in the same wave need nothing from each other and can run at the same time.

**Stage 0: build first.**

0. **`reads` and the `Page` split (§13).** Adds `read`, `map`, `zip` and `reads::page`, and moves
   the store and `now` out of `Parts` and `Page` into `Shared` and `Writes`. Deletes nothing
   from §8. Needs nothing. It ends with the About win gate measured.

**Wave 1: needs nothing new.**

1. **Optics and `over` (done).** Adds the prism and the traversal beside `Field` in `viewtree`, `over`,
   their laws in `laws.rs`, and the composition theorem. Deletes
   `gap::Mark::{row_class, secondary, press}`, because drawing moves into the traversal and
   `over`. Needs nothing.
2. **The seven stateless components as functions (done).** Adds `label`, `button`, `toggle`,
   `checkbox`, `choice`, `field` and `action_sheet`, with an option carrying an act or a link.
   Deletes `component.rs` and its `new`, `Ev` and `Out`, `PlacedChoice` and `PlacedToggle`,
   and the example's hand-drawn `toward` button. `kit::{button, disclosure}` stay until a
   stage moves every application caller. Needs nothing.
3. **Token defaults and motion (done).** Adds the defaults in `tokens.css`, `components::motion`, and the
   contract test that writes the file from `components::look`. Deletes `sheet::OVER_MS`. Needs nothing.

**Wave 2.**

4. **The layout monoid and the pile.** Adds the named layouts with `empty` as unit, and
   `lists::list` and `lists::grouped` with their three cases, and their laws. Deletes the example's
   index-keyed rows in `page.rs`. Needs 1.
5. **The frame: `shell::page`.** Adds `read_after`, `shell::page`, and the blanket `Page` for a
   page with writes. Deletes the hand-written `Page` items in
   the example and its `offline_line`, which the root draws. Needs 0 and 1. Runs beside 4.
6. **The gallery.** Adds `catalogue()` in each module, the gallery crate and page, and the picture
   gate at 390 × 844 and 1280 × 800. Deletes nothing. Needs 2 and 3. Runs beside 4 and 5.

**Wave 3.**

7. **The diagnostics (done).** Adds `#[diagnostic::on_unimplemented]` on each structure's bounds and one
   `trybuild` case per wrong page of §3.6. Deletes nothing. Needs 1, 4 and 5. The rows whose structure is not yet there (`Layer<A>` with
   `layers`, and `validate` with `submit`) get their diagnostic and case in stage 11's pieces.

**Wave 4.**

8. **The catalogue extension and the worked pages (done).** Adds the law, refused-page and worked-call
   lines to #71's generator (§5), a doctest on every surface item, and the two pages of §6 as
   compiled files in `crates/components/examples/`. Deletes nothing. Needs #71 merged, and 6 and
   7. It shows the catalogue under its cap.
   After run 1 the catalogue also prints what that run read elsewhere (§5): how a schema is
   declared, how a page is mounted and the fields of every enum's variants.

**Then.**

9. **The test of §10 (done),** both runs: run 1 with what stages 1 to 8 had, run 2 (one real page)
   after run 1's pieces. The session draws marked placeholders ("missing: card"). The output is the
   measures and the ordered list of missing pieces, checked against §9; §10 records them. The next
   stage takes run 2's list. Needs 8.
10. **The authoring axis (§14)**, only after the About gate of stage 0 is met. Needs 0.
11. **One library or piece per stage, most repeated first** (§9). Each comes with its catalogue
    entry, laws and pictures, and replaces every hand-drawn instance in the example and the recipe
    box. Its deletions come with it: `item` (done: rows 6 and 9 of §9) took `Task::view`, its `Mark` calls and `gap::Row`; `shell::sheet`
    and the folds take `Sheet::drawn`, `Disclosure`'s body, one layer stack and `Fold::of_open`.
    A piece that adds `Layer<A>`, or a `submit` that takes `Valid`, also adds that row's
    `#[diagnostic::on_unimplemented]` and its `trybuild` case (§3.6).
    Each needs 8. Pieces that share no module can run at the same time.
    Done so far: the chip row (§9 row 10), with the two layout steps that run 1 asked for,
    the store of record that a page hosts, the page's main act, numbered rows and an empty list's
    press. The recipe box says only "No recipes yet" when it is empty, with no press of its own,
    because the main act "Add" is on the same screen (§10 asks for an Add press there). Also done: the
    looks that the recipe box showed to be wrong at phone width: the toast, what a sheet covers, its
    sides and its title, a lit chip's width, a refused item's words, the mark of an item that opens, an
    unavailable button's reason, and a field in a row. Also done: an undo that belongs to its write
    (`viewtree::state::Update::undoable`). The page gives each write its inverse and the words that announce
    it. The runtime shows the notice, takes it away when the store refuses the write, and writes the
    inverse on a press. It took `Effect::Offer`, and the recipe box's undo act and `reply`. Also done: the shared
    part that keeps records by name (§10 run 2, item 4). An application declares the record and its
    fields, and `prosopon_store::records::Records` gives the stored events, the part, its fold and the
    inverse of a write. It took the recipe box's schema body, `Part`, `Recorded` and `Folded`.
    Also done, from run 2's list: the room at a page's end under a notice, a refused row that keeps
    its press's label, the search field's clear cross, the gap around a list, and the catalogue's
    misread lines. Also done: the worked page with a shared part keeps its list with those records, and
    its "Got it" can be undone. A count that is not zero is stored by `records::not_zero`. Also done: one owner
    for the foot of a page (`floor.ts`): a thing says its layer with `data-foot`, and its place, a sheet's
    cover and the room at the page's end are read off that set. The phone's keyboard is its lowest layer.

## 12. The order of the catalogue, and what a page reads as

The catalogue lists items by crate and module, as #71 sorts them. The extension ends it with the
surface in the order a page is written. That order is for the reader of a page and the agent's
brief, not a course for a learner:

The order is six steps: data, reads, view, acts, libraries and inside. After them it says where
an application's files go. It lives in `ORDER` in `crates/catalogue/src/catalogue.rs`, which names
only what master holds, and this paper keeps no copy of it.

**The common call is the shortest.** The most-used pieces, in the measured order of §9:
`meta`, `lists::list`, the marks (no call at all), `shell::page`, `button`, `item` (the row and
the card), `section`, `link` and `chips`. Each has at most three arguments, but for `chips`,
which takes four as `choice` does: the group's name, what is lit, the options and what a tap
does. The variants (`.tone`, `.opens`, `lists::grouped`) are longer only for the rarer case.

A generality that makes one of these calls longer is rejected. A structure that makes a wrong call
fail to compile is kept, even when its signature is generic. A page reads as its content: the About
page's shape is 20 lines or fewer in place of about 106 (§13), and its body is its words and its
readings.

## 13. What the first page needs: `reads`

The first user of the page runtime is an About page: two server readings, no writes. This section
designs only what that page needs, and nothing is built ahead of it. The command store of #69 is
being reverted, so nothing here uses `History` or `Commands`.

```rust
pub fn read<Q: Question>(q: &Q) -> Read<Q::Answer>;       // one question: a path and a FromJson answer
impl<T> Read<T> {
    pub fn map<U>(self, f: fn(T) -> U) -> Read<U>;
    pub fn zip<U>(self, other: Read<U>) -> Read<(T, U)>;   // strict: waits for both
    pub fn reading(self) -> Read<Reading<T>>;              // waits for nothing; the view gets the standing
}
pub fn head(title: impl Into<String>) -> Head<Never>;     // a title, and `.text(node)` for what else it says
pub fn page<T>(head: Head<Never>, reads: Read<T>, view: fn(&T) -> Node<Never>) -> Page<T>; // reads::page
```

The expression gives the set of questions the page asks: `questions(read(q)) = {path of q}`, and
`map` and `reading` keep the set and `zip` joins them. A question carries its place, the path the
host fetches, so the runtime listens to one `Fetching::Get { path }` for each path in that set and
a `Fetching::Wait` when the server is out of reach; a web host serves every path in one general
way. The answer's body decodes with `prodrome_json::FromJson`. The runtime asks again after a
lost connection and on the press, and knows when every answer has come. The page writes none of this.
The view gets `&T`, never a standing. The part of a page that reads no answer is its `Head`, given
once next to the reads: a title and any text. The application gives one `Frame` to the runtime, once
(`Reads<D, F = Plain>`): `Frame::draw` takes the frame's `Data`, the page's `Head` and its `Standing` (`Shown`,
`Behind { body, since }`, `Loading`, `Refused { words }`) and draws both inside the application's
chrome, with the `Again` press as the retry. Every frame is handed the head in every standing. A frame may ignore it,
so a law checks that the library's frame draws it; a frame that wants the title in the shell's bar
(`components::shell::page`) draws it there. `since` is when the source heard the newest of the answers the page holds, in
milliseconds since the epoch: the source stamps each answer when it arrives, because the runtime is
pure and has no clock, and the same instant is what `Behind` in the store pages already carries.
`Behind` is shown only when an answer was heard; offline before a first answer stands as `Refused`.
A server's refusal arrives as its own heard case, `Refused { words }`, and stands as
`Standing::Refused` in the server's words; a body that does not decode stands as `Refused` in the
decoder's words. A refusal is an answer: the server was reached, the refusal replaces what was
held for its path, and every other question stays asked and shown. The sources are a function of
what is held and whether the server was reached: online, one `Get` for each question that is not
refused. No timer asks a refused question again; `Again`, and `Online` after a loss, forget the
refusals, and a reload starts with none. A page with one refused question among answered ones has
no press for it, because the frame is told only how the whole page stands. No response, or a status of 500 or more, is no verdict
(the server may come back): the web source hears `Unreached`, and the host's `Get` and `Post` answer `Answer::Unreached`, by the one
rule `effects.reached`. A status below 500 is a refusal, with the server's words. `Plain` is the library's own drawing (§1). A page cannot
name the frame. A page that wants to draw its own loading asks with `reading()`, which hands it the
`Reading` of its answer. A host mounts a program of reads with no `surroundings`.

What the chrome needs besides the page, such as the person's time zone for `since`, is
`Frame::Data`: a type that decodes with `prodrome_json::FromJson`, which the host gives once, as the
runtime's flags. It is the frame's and never the page's. `Plain` reads nothing, so its host passes
`null`.

**A finding about `Page`.** Today `Page` forces a store on a page with no writes, in three places.
`Parts` has `type Store: Store`, with `Replica`, `shared_event`, `store` and `store_mut`.
`Page::init` returns the replica. And `Page::now`, which only says when a write is sealed. So the
About page must name a store whose `seal` never runs, and write a clock it never uses. The change:

- `Parts` keeps `Known`, `Event`, `place`, `apply` and `read`. The store and its four items move to
  `Shared: Parts`, which the derive writes only when a field is `#[place(shared)]`.
- `Page` keeps `State`, `Act`, `Effect`, `Flags`, `act` and `view`. `init` returns its first acts
  and effects. The replica and `now` move to `Writes: Page`, implemented only by a page with
  writes.
- `reads::page` implements `Page` with no store at all. Its runtime holds the newest answer to each
  question, as `Computes::Server { newest }` does today.

**The win gate,** for a later session to measure on the application's About page:

- The shape lines fall from about 106 to 20 or fewer, with the 45 lines of content unchanged.
- `Hold`, `Ask`, `Model`, `Msg`, the per-reading arms of `Held::of`, the retry list and
  `subscriptions` are gone from the page.
- The page's pictures are equal, at 390 × 844 and 1280 × 800, in every standing.

These figures were relayed from the application, which this paper does not read.

**The five questions.**

1. **Meaning.** `Read<T>` is a set of questions with `Answers → Standing<T>`. The page is
   `view ∘ value`, a pure function of its readings (the (d) part).
2. **Already there.** `kit::Reading::{map, both}`; `Computes::Server { reading, newest }`; `Heard`
   and the page runtime's `Input` and `Reply`; `prodrome_json::FromJson`; `Program::subscriptions`.
   `Syncing::Send { needs }` stays for a page with writes, which asks its readings by name.
3. **Laws.** The applicative laws. `questions` maps `map` to the same set and `zip` to the union.
   `reading` asks the same questions and never shows loading for its own question once it has an
   answer or a refusal. A refusal of one path changes neither how another path's answer stands nor
   whether it is asked, and `Again` leaves every question asked. Asking an answered question again changes nothing. A page whose answers do
   not change does not redraw. The head is drawn in every standing. `Behind` is never shown before a
   first answer. Both are property tests in `crates/viewtree/tests/reads.rs`.
4. **By construction.** The view sees `&T`, so it cannot draw a loading state or a retry of its
   own. Every frame is handed the head with every standing, and the law checks the library's frame draws it. The
   standing is a sum, and `Behind` holds the instant it needs, so it cannot be built without one. There is no store type, so no write can be written. The questions are known before any
   answer comes, because there is no bind. The dependent question is the named `read_after` (§3.3).
5. **What goes.** In the page: `Hold`, `Ask`, `Model`, `Msg`, the arms, the retry list and
   `subscriptions`. In `viewtree`: the store and `now` that a page with no writes is made to name.
   In an application that hosts such pages: the per-page table of paths, its own question trait,
   the bridge that turns a reading's name into a request, and a second decoder beside `FromJson`.
   After the head, `since` and refusal words: a page-name special case in the host's frame, a fake
   `Online` input that stood for a refusal, and the words of a refusal encoded as a bad body.

## 14. The authoring axis: who authors a write

A page's own write is authored in one of two ways:

- **(a) in the machine.** The tab calls `seal`, as the example does (`office.rs`, `Page::now`).
- **(b) by the host's door.** The page's write goes out as an effect, and the door signs it. The
  store learns the write's name from the door's answer. It holds the write as the person's own from
  the tap, and counts it as settled when a reading's heads descend from it.

There is one `Store`, with the author as a parameter chosen once when the page starts, as
`Computes` is for who computes `f`:

```rust
pub enum Authors<S: Store> {
    Tab  { seal: fn(&mut S, &S::Event, u64) -> Result<(), String> },
    Door { ask: fn(&S::Event) -> DoorAsk, named: fn(&S::Answer) -> Option<ObjectKey> },
}
```

Under `Door`, an own write is held under the tap's key until the door names it, then under its
name. It is on its way until a reading's heads descend from that name, and refused when the door
refuses. Its gap is the same three cases either way (§1). A page with no writes, §13, has no
author.

The reason is practical. In a real application, writes are signed at the host's replica door. A
store that is always the author needed a second author or a second carrier each time it was tried.
A page with writes uses this axis only after the About test of §13 wins.

**The five questions.**

1. **Meaning.** An own write is its event, its name once known, and its standing. It is settled
   when some reading's heads descend from its name. The author decides who gives the name: the tab
   at `seal`, or the door in its answer.
2. **Already there.** `Store::{seal, own}`, `Standing`, `Computes` as the pattern,
   and `Asking` for the door's ask.
3. **Laws.** Given the same events and door answers, `Tab` and `Door` give the same `Known` once
   every name is known. A write is the person's own from the tap under both, with no flicker.
   Settled is monotone. A write the door never names stays on its way, then kept here, and is
   never dropped.
4. **By construction.** The page does not know its author: `act` returns the same `Update` either
   way. The runtime makes the door's ask, so the page's `Effect` still holds no write. A name comes
   only from the door's answer, so the tab cannot make one up.
5. **What goes.** In applications, the second author or carrier. Nothing in this repository, and
   nothing is built until the About test wins.

## The five questions, for the whole

1. **Meaning.**
   - A part is `act : Known S × Act → Update S` with `view : Known S → Node Act`.
   - Inside are an optic family (lens, prism, traversal) embedding parts by `over`, two monoids
     (layout, layers) and an applicative (readings).
   - On the surface, a leaf is a function of data, and a library is functions defined on one
     structure.
2. **Already there.** The lens (`Field<S>`, `Update::over`), pieces of the traversal (`Keyed`,
   `Kids::Keyed`, `mark`), the applicative (`kit::Reading::{map, both}`), the layers monoid
   (`Layers`/`Stack`) and map (`Node::map`). Missing: the prism, the traversal as one piece,
   `over`, the named layouts, the diagnostics, `catalogue()`, the surface extension of #71's
   catalogue, the token defaults, and the libraries (each clears three uses, §9).
3. **Laws.** The instance laws of each structure in `laws.rs`; the composition theorem (G, C, H
   and stillness hold for a composition when they hold for its parts); laws 1 to 6 per piece over
   `catalogue()`.
4. **By construction.** Each structure's wrong page fails to compile, with an error that names the
   fix (§3.6). A leaf never sees a gap, and a piece takes no class. A state missing from the
   catalogue is missing everywhere. The agent's brief is #71's catalogue, extended with
   laws, refused pages and worked calls, and computed from the code where it is read (§5).
5. **What goes.** Everything listed in §8: the `Component` trait and seven needless circuits, the
   placed twins, the leaf-shaped `Sheet` and `Disclosure`, one layer stack, `Fold::of_open`, the
   class-taking helpers, hand-written `Page` items, and in pages every `lift`, wrapper, forwarding
   arm and "which is open" flag.

### Two simplicities

- **Behaviour gets simpler.** Every list loads and empties the same way. Every refusal sits in one
  place in the store's words. Every destructive act asks the same way, and every reading page waits
  and retries the same way. On its way is never shown.
- **Code gets simpler.** One kind of thing instead of three, and leaves are functions. No page
  writes a wrapper, a forwarding arm, an act arm for a stateful piece, or a `Mark`. A reading page's
  shape is 20 lines or fewer instead of about 106.
- **The cost.** Library authors write the diagnostics and their `trybuild` cases, give every
  surface item a law and a worked call, and keep the surface part of the catalogue within a
  third of the agent's budget. The test of §10 shows whether that cost buys
  reuse.
