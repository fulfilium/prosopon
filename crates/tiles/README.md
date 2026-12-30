# tiles

`tiles` lays pages out as one tree of tiles, as a tiling window manager does. A host changes the
tree only by acts, and no act reads the screen. `arrange` is a function of the tree and a viewport:
it answers which tiles are drawn, where, and which stand behind a crumb. On a wide viewport a page
opens beside the one it came from; on a narrow one the same tree draws it alone, with a crumb back.
The crate depends on nothing but the standard library and draws nothing itself.

Run `cargo run -p tiles --example notes` to see three panes at a wide and a narrow viewport.

## Start

```rust
let home = Tabs::of(Tree::Leaf(Pane::Notes));
let tiles = Tiles::new(home, Policy::default())?;
let tiles = act(tiles, Act::Open(Pane::Note(1)));
let drawn = arrange(&tiles, Viewport { w: Px(1280), h: Px(800) }, &measures);
```

`Pane` is the host's type and implements `Page`. The root (`Tabs`) holds the workspaces, and one of
them is drawn at a time; a root of one workspace draws no crumb row of its own.

## The model

- **A page** implements `Page`: its kind (an open of a page of the focused page's kind replaces
  it), its `Shape` (a least width, and a ratio for a page typeset to a fixed size), its `Pin`, the
  `Share` that says how a new line divides the room of two pages, and the shape of the pages it
  opens.
- **A tree** (`Tree`) is a leaf or a row. A row (`Panes`) has two panes or more and a line between
  each two. It is a zipper: one pane has the focus and the others stand before it and after it, so
  a focus that names no pane cannot be written. A row inside a row runs along the other `Axis`
  (`Across` or `Down`), so its type names none.
- **A line** has a `Place`: a fraction of the whole width, or height, that the workspace has, and
  not of its row. A pane has no size of its own; it has the room between the line before it and the
  line after it. So a line that moves changes the two panes at it, and every other line, in this
  row and inside those panes, stays where it is.
- **`Tiles`** holds the root, the home it started from, the `Policy`, where a person last put a line
  between two kinds of page (`Habit`), and the counter that gives each opened page a fresh `Id`. A host keeps a page's running state by that `Id`.
- **A pinned leaf** stands at its workspace's end and stays when the pages beside it are replaced.
- **`Policy`** bounds the free tiles of a workspace (`most`) and says what an open beside does
  with the tiles after the focused one: `Beside::Replace` closes them, as Miller columns do, and
  `Beside::Insert` keeps them. At the bound, either rule replaces the focused leaf. A bound of one
  opens every page in place. `Policy::default()` is `Replace` at the bound this crate's first host
  uses.

## The acts

`act(tiles, Act) -> Tiles` is total and keeps the tree well formed (`Tiles::check`):

- `Open(page)`: a page shown already is focused; one of the focused leaf's kind replaces it; a
  pinned page docks at the end; any other opens beside the focused leaf, by the policy. The new
  line divides the focused pane alone: where the person last put a line between two pages of these
  kinds, if that is inside the pane, else by the two pages' shares.
- `Below(page)`: the page goes under the focused leaf, in a row down.
- `Close`: the pane before the closed one takes its room and the focus, so the line before it goes;
  for the first pane it is the pane after and the line after. So a close right after an open
  leaves every line where it was.
- `Focus(id)`, and `Move(dir)`, which swaps two panes and leaves the line between them.
- `Slide { before, after, to, others }`: the line between two leaves goes to a place. A host makes
  no `Slide` itself; it asks a divider for one (`Divider::pulled`).
- `Put { leaf, beside, edge }`: the leaf goes from where it stands, as `Close` takes it, and next to
  the leaf `beside` on `edge` (`Dir`), as an open puts it. It keeps its id and stays in its
  workspace; a pinned leaf, or one put across workspaces, stays where it stands, and beside a
  pinned leaf a leaf goes before it. The focused leaf stays focused.
- `Hold(page)` and `Release`: a host docks a pinned page at the focused workspace's end, or lets it
  go, without moving the focus or any line between the other pages. The docked page's line comes
  back where it was. While it is docked, a person's act makes the tree it would make without it,
  but for where a new line opens: the pane it divides is smaller.

## The arrangement

```text
arrange(tiles, viewport, measures) = place(walk(tiles.root, viewport, measures), viewport)
```

`walk` is one recursion from the workspace. A row has one list of arrangements, the runs of its
panes that hold the focused one: a longer run first; of one length, the row's own axis first, then
the other; then the run that reaches further past the focused pane; and the focused pane alone at
the end. The row takes the first whose panes are all drawn whole in its rectangle, so a larger
viewport never draws fewer of its panes. Where the lines stand has no part in that. Which neighbour
is drawn can differ between two sizes. `Measures::tall` is the least height of a flowing page in a
stack; pages side by side ask no height, since leaving one out would give no page more. So a
window too low for a stack still draws every page that its width holds.

A line is drawn at its place, the gap half on each side of it. Where a pane would be under its least
size there, the line is drawn as near its place as that pane lets it, and its place stays as it is:
in a larger viewport it is back. A row drawn along the other axis than its own is turned. Its lines
are then fractions of the pane it fills, so they move with that pane, and it has as many positions
as its panes have parts of the whole (`Place::PARTS`): in a pane that is longer in pixels than in
parts, a dragged line can stop up to half a part and half a pixel from the pointer.

The answer (`Arranged`) holds the drawn tiles (`Placed`: a rectangle, a page and its `Opens`), the
crumb rows, and the dividers. Together they cover the viewport exactly. A `Divider` says where its
line is and the range it can be dragged in with every other line where it is and every pane at its
least size or more. `Divider::pulled(Pull)` answers the `Slide` for a drag to a pixel, for the arrow
keys, for the two ends, or for a press that walks through the notches. The notches are the
quarters, the thirds and the half; a drag that ends within half the gap of one ends on it.
`Measures` holds the lengths a host chooses, and `RootRow` says where the root's
crumb row stands.

## Three traits

- `Page` is all that `act` and `arrange` need.
- `Home: Page` adds the page a page is opened from; `follow(tiles, page)` opens that chain first. A
  free page shown already only takes the focus; a pinned one still has its chain opened, since a
  host can hold it without anybody having opened it.
- `Address: Home` adds a printed form; `print` and `parse` then keep the whole tree in a string. The
  lines are not in it: `parse` takes them from the tiles it is given, so an address opened on
  another device shows the same pages with that person's own lines.

## Between workspaces

A workspace is named by the page it was declared with, and the root's crumbs carry that page
whatever is open, so no two workspaces are declared with one page. An open never leaves the focused
workspace. `switch(tiles, page)` goes to the workspace declared with `page`: another one as it was
left, the focused one back to its home. `go(address, tiles)` is a press outside every page: a tree
is read as `parse` reads it, a workspace's page is a switch, any other page is followed from the
focused workspace, and a string that names no page moves nothing. `parse` reads a bare page as an
address that stands alone, so it starts from the declared homes. `print` writes a bare page where
`parse` and `go` read it as the same tree and the page is not a pinned one with a chain. It writes
the whole tree otherwise.

`parse(&print(&t), &t)` is `t`, its lines included. So a host whose own act changed the tree can
print the address and read it back, and nothing moves. An address without the docked page leaves
the other lines where they are too, and keeps where the docked page's line stood.

## A history of trees

`entry(&from, &to, viewport, &measures)` says how a host's history takes a move: `Entry::Replace`
where nothing new comes into view, that is, `to` holds the pages of `from` in the same shapes and
its focused leaf is one `from` draws on the viewport; `Entry::Push` where a page comes or goes, or
the focus moves to a leaf that was behind. A host keeps one printed tree for each entry, so Back
reads it with `parse` and restores every workspace.

## Kept as data

`save(&tiles)` answers plain values of this crate's types (`Saved<P>`), with no id: the tree with
its lines, and the habits that say where a new line opens. `load(&saved, &lineage)` reads them into
the lineage's home and policy, with fresh ids, or answers why the tree is not well formed (`Unfit`):
a tree crowded under the receiver's bound is `Unfit::Crowded`, never read as another tree. A host
stores the one value however it stores values.

## The laws

The laws are properties over generated trees, policies, acts and viewports, in `tests/laws/`.
Each law holds for every policy and every measures. Two state where they apply in terms of the
bound: an open that inserts can be undone by `Close` only where the bound leaves room, and an open
along a chain closes back only where the bound holds the chain.

## What it does not do

No floating point, no floating windows, no drag targets, and no drawing of its own: a host draws
what `arrange` answers. An open places a page beside the focused leaf, and `Put` moves a leaf
within its workspace; no act moves one to another workspace or to the far edge of a row.

## Develop

`cargo test -p tiles` runs the laws and the example. The laws run over sequences of acts; after a
change, run them once with `PROPTEST_CASES=20000`.
