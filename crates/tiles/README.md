# tiles

`tiles` lays the pages of a person's applications out on one desk, as a tiling window manager lays
out windows. A pane holds the pages you came through, in order, and panes stand side by side or one
above the other. A host changes the desk only by acts, and no act reads the screen. `arrange` is a
function of the desk and a viewport: it answers which pages are drawn, where, and which are a name in
a row of crumbs. On a wide viewport a page stands beside the one it came from; on a narrow one the
same desk draws it alone, with the names of the others above it. The crate depends on `serde`
alone and draws nothing itself.

Run `cargo run -p tiles --example notes` to see three pages at a wide and a narrow viewport.

## Start

```rust
let desk = Desk::new(&Pane::Notes, Policy::default());
let desk = act(desk, Act::Link(Pane::Note(1)));
let desk = open(desk, &Pane::Outline);
let drawn = arrange(&desk, Viewport { w: Px(1280), h: Px(800) }, &measures);
```

`Pane` is the host's type and implements `Page` and `Home`.

## The model

- **A page** implements `Page`: its kind, its `Shape` (a least width, and a ratio for a page typeset
  to a fixed size), the `Share` that says how a new line divides the room of two pages, and the
  shape of the pages it opens. `Home` adds the page it is opened from.
- **An application** is a page that nothing opens, and every page opened from it: `application(page)`
  is the end of the page's `home` chain. The crate holds no list of applications.
- **A path** (`Path`) is one page, or a row of the pages you came through with one in focus. A page
  is in a path once. The pages of a path may be of any application; the path is that of its first
  page.
- **A tree** (`Tree`) is a path, or a row of panes. A row (`Panes`) has two panes or more and a line
  between each two. It is a zipper: one pane has the focus and the others stand before it and after
  it, so a focus that names no pane cannot be written. A row inside a row runs along the other `Axis`
  (`Across` or `Down`), so its type names none.
- **A line** has a `Place`: a fraction of the width, or height, of the whole desk, and not of its
  row. A pane has no size of its own; it has the room between the line before it and the line after
  it. So a line that moves changes the two panes at it, and every other line stays where it is.
- **`Desk`** holds the tree of panes, the paths you left (`left`), the `Policy`, where a person last
  put a line between two kinds of page (`Habit`), and the counter that gives each opened page a fresh
  `Id`. A host keeps a page's running state by that `Id`. An application has one path at most, on a
  pane or in `left`.
- **`Policy`** bounds the pages of a path after its first (`more`), and the panes of the desk by the
  same number. It says what a link does with the pages after the one in focus: `Beside::Replace`
  closes them, as Miller columns do, and `Beside::Insert` keeps them. In a full
  path the page takes the place of the one after the page in focus, or of that one at the end.

## The acts

An application is opened with `open(desk, page)`. Where a pane shows it, that pane takes the focus.
Else the focused pane shows it as you left it, or its first page, and what that pane showed goes to
`left`. No line between panes moves, and twice is once.

`act(desk, Act) -> Desk` is total and keeps the desk well formed (`Desk::check`):

- `Link(page)`: a page the path in focus holds takes the focus; one of the kind and the application
  of the page in focus replaces it; any other goes right after it, by the policy. No other path
  changes, and the page may stand in another pane too. The new line stands where the person last put
  one between two pages of these kinds, if that is inside the page it divides, else by the two
  pages' shares.
- `Open(page)` is `open`. `Beside(page)` puts the application in a new pane right after the focused
  one; one that a pane shows takes the focus.
- `Leave(id)` takes a pane away. Its path goes to `left`, so its application's next `open` gives the
  pages and the focus back. The pane before it takes its room. The only pane stays.
- `Close` takes the page in focus out of its path. The page before it takes its room and the focus,
  so a close right after a link that added a page leaves the path as it was. The first page stays.
- `Focus(id)`, and `Move(dir)`, which swaps two panes and leaves the line between them.
- `Slide { before, after, to, others }`: the line between two pages goes to a place. A host makes no
  `Slide` itself; it asks a divider for one (`Divider::pulled`).
- `Put { leaf, beside, edge }`: the pane of one page goes next to the pane of another, on `edge`
  (`Dir`). It keeps its path, and the page in focus stays in focus.

A path that comes to a pane of another size keeps each line that is inside it, and the rest open
again as new ones do.

## The arrangement

```text
arrange(desk, viewport, measures) = place(walk(desk.panes, viewport, measures), viewport)
```

`walk` is one recursion from the outermost row. A row has one list of arrangements, the runs of its
panes that hold the focused one: a longer run first; of one length, the row's own axis first, then
the other; then the run that reaches further past the focused pane; and the focused pane alone at
the end. The row takes the first whose panes are all drawn whole in its rectangle. A path is a row of
pages and is arranged by the same rule in the pane it has. A pane is drawn whole where its page in
focus is, so the panes come first and then the pages in each. A larger viewport never draws fewer
panes. Where the lines stand has no part in which panes are drawn. `Measures::tall` is the least
height of a flowing page in a stack; pages side by side ask no height, since leaving one out would
give no page more.

What a row leaves out is a name in its row of crumbs. A pane drawn alone gives that row to the path
inside it, so in a narrow window one row names every page and every other pane, in order.

A line is drawn at its place, the gap half on each side of it. Where a pane would be under its least
size there, the line is drawn as near its place as that pane lets it, and its place stays as it is:
in a larger viewport it is back. A row drawn along the other axis than its own is turned. Its lines
are then fractions of the pane it fills, so they move with that pane, and it has as many positions
as its panes have parts of the whole (`Place::PARTS`): in a pane that is longer in pixels than in
parts, a dragged line can stop up to half a part and half a pixel from the pointer.

The answer (`Arranged`) holds the drawn tiles (`Placed`: a rectangle, a page, its `Opens`, and at the
head of each pane the application that `Leave` would take away), the crumb rows, and the dividers.
Together they cover the viewport exactly. A `Divider` says where its line is and the range it can be
dragged in with every other line where it is and every pane at its least size or more.
`Divider::pulled(Pull)` answers the `Slide` for a drag to a pixel, for the arrow keys, for the two
ends, or for a press that walks through the notches. The notches are the quarters, the thirds and the
half; a drag that ends within half the gap of one ends on it. `Measures` holds the lengths a host
chooses.

`stands(desk, page, viewport, measures)` says what a press of an application's name would do:
`Focused`, `Drawn`, `Behind`, or for one on no pane `Fits` (it can stand beside) or `Away`.

## An address

`Address: Home` adds a printed form of a page; `print` and `parse` then keep the panes in a string:
which pages are in which pane, and the focus of each. Two things are not in it: the lines, and the
paths you left. `parse` takes them from the desk it is given, so an address opened on another device
shows the same pages with that person's own lines. A page
keeps the id it has in the path of the same application, so a host leaves it running.
`parse(&print(&t), &t)` is `t`.

A bare page is an address too. `parse` reads it as the page's `home` chain in one pane, and `print`
writes it where that is the desk. `go(address, desk)` is a press outside every page: a page that is an
application is `open`, any other is a link from the page in focus, and a tree is read as `parse`
reads it. A string that names no page leaves the desk as it is.

An application that an address takes off the panes goes to `left`, so its button brings it back.

## A history of desks

`entry(&from, &to, viewport, &measures)` says how a host's history takes a move: `Entry::Replace`
where nothing new comes into view, that is, `to` holds the pages of `from` in the same shapes and
its focused page is one `from` draws on the viewport; `Entry::Push` where a page comes or goes, or
the focus moves to a page that was behind. A host keeps one printed desk for each entry, so Back
reads it with `parse`.

## Kept as data

`save(&desk)` answers plain values of this crate's types (`Saved<P>`), with no id: the panes with
their lines, the paths you left, and the habits that say where a new line opens. `load(&saved, &desk)`
reads them under the policy of `desk`, with fresh ids, or answers why they are not a desk
(`Unfit`). `Saved` has serde's `Serialize` and `Deserialize` where
the page and its kind have them, so a host writes the one value in any format of serde.

## The laws

The laws are properties over generated desks, policies, acts and viewports, in `tests/laws/`. Each
law holds for every policy and every measures. One states where it applies: a `Close` undoes the link
before it where that link added a page and closed none.

## What it does not do

No floating point, no floating windows, no drag targets, and no drawing of its own: a host draws
what `arrange` answers. There is one desk, and no act names another.

## Develop

`cargo test -p tiles` runs the laws and the example. The laws run over sequences of acts; after a
change, run them once with `PROPTEST_CASES=20000`.
