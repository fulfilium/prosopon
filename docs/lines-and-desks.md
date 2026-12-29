# A line is a thing you move, and an application is not a desk

A design note for `crates/tiles`, `crates/tileshost` and the host in `web/src/prosopon/tiles.ts`. Nothing in it is built. Part 1 is about the line between two panes; it can be built and merged alone. Part 2 is about applications and desks, and builds on part 1. The pictures are drawn, not taken from a page: [`lines-and-desks/drawings.typ`](lines-and-desks/drawings.typ) makes them.

## The answer in short

1. A row keeps where its lines stand, as fractions of the window. It keeps no weights. A drag writes one number, so it changes the two panes that touch the line and no other.
2. A small window displaces lines when it draws them and does not write them, so the old window size gives the old layout exactly.
3. An application leaves the tree. The tree says where panes stand; a pane holds the pages you walked through; pressing an application's button changes what the pane in focus shows.
4. A second desk does not earn its place in the first build. The root holds one desk. This is decided; two of the pictures show what a second desk would have looked like.

## The pictures

### The phone, 412 wide

| Mail, in a message | Calendar is pressed | Mail is pressed, Today stands beside it |
|---|---|---|
| ![Mail shows a message, with Inbox and the message named above it](lines-and-desks/01.png) | ![Calendar shows Thursday](lines-and-desks/02.png) | ![Mail shows the same message, and Today is named at the right of the row above it](lines-and-desks/03.png) |

- A press on Mail from the second picture gives the first one again: the message, not the inbox. Back from the second picture gives the first one too, because that is where you came from.
- The third picture is a desk that holds two panes, made in a wide window and then looked at on 412 px. The pane that has no room is a name in the row of crumbs that the phone has today. No row is added.

| "Today" is pressed in the third picture |
|---|
| ![Today fills the screen, with Close Today at its head and the message named above it](lines-and-desks/14.png) |

- Today fills the screen, and "Close Today" stands at its head as it does in a wide window. After it, the message is back and the desk has one pane. So a phone alone is enough to get rid of a pane.

### The window, 1440 wide, with one desk

Mail alone. Nothing on the screen speaks of desks.

![Inbox and a message side by side](lines-and-desks/04.png)

"Beside…" was pressed and Today chosen. The new pane took its room from the message alone, and the line after the inbox stands where it stood. A filled button is the application in focus; an outlined one is on the screen too.

![Inbox, the message and Today](lines-and-desks/05.png)

Calendar was pressed while the message had the focus. Mail's pane shows Calendar; Today and the line before it stand still.

![Calendar and Today](lines-and-desks/06.png)

### The window with two desks

This is what the second desk would look like if it is wanted: names at the left of the bar, apart from the applications.

![The desk Morning, with Mail and Today](lines-and-desks/07.png)

![The desk Writing, with Notes and Calendar](lines-and-desks/08.png)

### A line before, during and after a drag

The first line of three goes from a third to the half.

![Before: 472, 464 and 472 px](lines-and-desks/09.png)

![During: the first line is under the finger, and its press area is shaded](lines-and-desks/10.png)

![After: 712, 224 and 472 px](lines-and-desks/11.png)

The third pane is 472 px wide in all three. Today the same drag gives this: the weights become 2, 1 and 1, and the third pane goes from 469 px to 352 px although nobody touched it.

![Today's result: 704, 352 and 352 px, and the second line has moved](lines-and-desks/12.png)

The line and its press area, four times their size. The shade is for this drawing; the screen shows the line and the handle alone.

![A press area of 44 px around a line of 1 px and a handle of 4 px](lines-and-desks/13.png)

# Part 1: the line

## What it means

A layout is a partition of the unit square, and a window is a scale that takes the square to pixels. A line is a number in the square. Panes are what lies between lines; no pane has a size of its own.

Weights say something else: each pane's size is its weight over the sum of all weights, so one assignment changes every quotient. No correction to the drag repairs that, because the fact the person set ("this line stands here") is not in the state.

## The types

```rust
/// Where a line stands: a fraction of the desk's whole width, or height, in parts of 5040.
pub struct Place(u16);

/// Two panes or more with a line between each two, one pane in focus.
struct Row<L> { before: Vec<(Pane<L>, Place)>, focus: Pane<L>, after: Vec<(Place, Pane<L>)> }

enum Pane<L> { Leaf(L), Cross(Row<L>) }
```

- **5040** is divisible by every number from 1 to 10, so thirds and quarters are exact. A place taken from a pixel gives that pixel back in every window up to 5040 px.
- **The fraction is of the desk, not of the row that holds the line.** When an outer line moves, the lines inside the panes beside it stay where they are on the screen.
- **Panes and places alternate in the type**, so a row cannot have a line too many or too few. The emptiness of both sides is the one state the sketch above still allows; the built type has three cases (panes before, after, both), and `Unfit::Single` goes.
- **The axis is not written below the top.** A row across holds rows down, and those hold rows across.
- **Until part 2 the root is tabs, always.** It chooses the workspace, as today, and has no lines. Every host here has such a root (`Fit::Never`). A root that fits, which draws workspaces side by side, and tabs inside a row are written only by tests, and both go; `Fit` goes with them.
- **A line has no width in the meaning.** It is centred on its place and takes half its gap from each side. The price: of three equal thirds, the middle pane is 8 px narrower (472, 464, 472).

## The one general piece

```rust
/// Where the lines of a row are drawn: each at its place, unless a pane would be under its least size.
/// `spans` is the part of the desk the row covers, and `drawn` the pixels it has.
fn stand(places: &[Place], leasts: &[Px], spans: Range<Place>, drawn: Range<Px>) -> Vec<Px>
```

It walks the lines once forward, pushing each to at least the least size after the one before, and once backward, pulling each to at least the least size before the one after. Where every pane has room it changes nothing.

The state keeps the places a person asked for, in order; `stand` says what this window can show of them. `stand` replaces `apportion`, `Split::stops` and `binds`.

A drag starts from the picture in front of the person. If the window is so small that some lines of the row are displaced, the drag first writes those where they are drawn, and then the one that moved. So what you see while you drag is what is kept. A drag that ends where it began writes nothing.

## The laws

| Law | Why it holds |
|---|---|
| A move changes the two panes that touch the line | It writes one place; every other line of the row is at the place where it is drawn, or is written there first |
| A move to where it stands changes nothing | The rule above: such a drag writes nothing |
| Two moves of one line are the last one | Assignment |
| Moves of two lines commute, where neither is stopped by the other line | They write different places |
| A pane never goes under its least size; the line stops and does not push | The drag's range ends at the next drawn line that runs the same way, less the least size of what is between |
| Open then close is what was there before, where the open added a pane | Opening adds one line inside one pane, and closing removes that line. No other place is written |
| Another window size and back is the same layout | A window size writes nothing |
| One layout has one spelling | Rows are flat, the axis alternates, and a row's places are in order |

Four things to know before you accept these:

- **Commuting has a condition.** In 1440 px with a least size of 200, move the first of the lines at 480 and 960 to 900, then the second to 1200: the first stops at 760. In the other order it reaches 900. "It stops and does not push" makes this so.
- **A drag in a small window can cost the wide layout something.** Lines that the small window displaced are kept where the drag found them. The other choice is to leave their old places in the state; then a line nobody touched can jump during the drag, and the dragged line can miss the pointer. I tried that first, and it did both.
- **A grid of two by two has two spellings, on purpose.** Two columns of two have one long vertical line; two rows of two have one long horizontal line. They look alike until you drag.
- **An open does not always add a pane.** With `Beside::Replace` it closes the pages after the focus; at the policy's bound, and for a page of the same kind, it takes the focused pane's place. This is as today, and there a close is not its undo.

A model of `stand` and the drag, for one row, was run on 100,000 random rows, 46,891 of them squeezed. In all of them the dragged line went to the pointer, no other line moved, no pane was under its least size and the places stayed in order; 58,817 pairs of moves that did not stop each other commuted. The model was a short script and is not in the repository; the laws become tests in `crates/tiles/tests/laws/` with the code.

## The questions

**(a) A row inside a row that runs the same way.** It cannot be written. Where closing a pane would leave one, its panes and lines join the row around it. Places are fractions of the desk, so joining rewrites no place and moves nothing on the screen.

**(b) Panes that do not fit.** The tree keeps them and their lines. The window is drawn as if they were closed: their room goes to the drawn pane before them, else to the one after. A line that is still drawn stands at its fraction. When the room is back, so is the layout.

- A drag may pass the place of a line that is not drawn; that line then takes the same place, and the pane between gets its least size when the room is back. The other choice is a line that stops at something nobody can see.
- A row can be turned, when the window is tall and two panes fit only one above the other. Then the part of the desk the row spans is scaled to the pane it has: a line in the middle of its row stays in the middle. That is what `spans` and `drawn` are for.

**(c) Settling.** The line follows the pointer by the pixel. Within 8 px of 1/4, 1/3, 1/2, 2/3 or 3/4 of the desk, or of where the drag began, it stands exactly there. Back where it began, the line takes the place it had and not the pixel's. 8 px is half the gap: the pull is never wider than the line's own room. The arrow keys go to the next of those places, Home and End to the ends of the range, and a tap on the handle goes to the next place, as today. The rule is in Rust; the TypeScript host sends the pointer's pixel.

**(d) What holds a place.**

- The tree holds it, and the device keeps the tree (`save`, `load`). The address holds none, so Back never moves a line, and a shared address says what is shown and not how wide the sender's screen was divided.
- What a person does on the page (open, close, move, drag) gives a tree, and the host draws that tree and prints its address. Today the host prints the address and reads the tree back from it (`tiles.ts`, "the tree moves only when the address does"); without places in the address that would lose them.
- `parse(address, &present)` is for an address that comes from outside: Back, a link, a paste. If a row has as many lines as the row at the same position in the present tree, it takes all their places. If not, a line is kept where the page before it, or else the page after it, stands on the same side of a line now. Any other line is opened by the opening rule.
- So the README's law that `print` and `parse` keep the whole tree becomes: the whole tree but its lines. After a close and Back, the line of the pane that returns stands where the opening rule puts it.
- The opening rule: a new line opens where the person last put a line between these two kinds of page, if that is inside the pane being split; else by the two pages' declared shares. This is a memory of one number for two kinds, read only when a line is made.
- `tileshost::Shares` goes, with its guess. It exists because the tree did not hold what the person set, and it recognises a row by its kinds of page. That guess sets lines that stand. The memory above sets only a line that is new.
- Kept addresses: each application strips the weights from its kept addresses once, in the pull request that takes the new `tiles`. No second reader stays. An old address with weights that arrives later opens its head page, because `parse` is total. This repository keeps no such address.

**(e) A line a finger can take** (the row `tilehandle` of the plan)**.** The line keeps its look: 1 px, and a handle of 4 by 44 px. One style makes the part that takes a press `--tap` wide, 44 px, along the whole line, where the main pointer is a finger. It reaches 14 px into each pane; a page's text starts at 16 px. With a mouse the press area stays the 16 px gap, because 14 px more would cover the scroll bar of the pane before it. A scroll that starts within those 14 px takes the line instead of the page: that is the price for a finger.

## What goes

| Goes | Because |
|---|---|
| `apportion.rs` (72 lines), `Split::stops`, `binds` | `stand` |
| `Share` in the tree, the address and `Act::Resize`; `Policy::steps` | The act is `Slide { before, after, to: Place }` |
| `Tiles::reshared` and `tileshost/src/shares.rs` (124 lines) | The tree holds what the person set |
| `Stop` in `tiles`, `Notch` on the wire, and `nearest`, `stepped`, `snap` in `tiles.ts` | The wire carries the line's range and place |

`Move` swaps what two neighbouring panes hold, and the line between them stays. `Put` is a close and an open. `Hold` opens a pane at the end and takes its room from the last pane alone; `Release` gives it back.

`Page::share` stays as what a page declares about its first width. Nothing else reads it.

# Part 2: the application and the desk

## What it means

Three facts are one value today:

- An **application** is what can be shown. It is the end of a page's `home` chain, which every page already declares. It is a name of something to open and has no place in the tree.
- A **desk** is where things stand: rows, lines and panes.
- The **focus** is where you are: the pane, the page in it, the item on the page. It decides what a key does.

Today a workspace is all three, named by its page. So each application has its own arrangement, one workspace is drawn at a time in every host here, and a page has to be declared pinned to stand beside another application's.

## The types

```rust
/// The pages you came through in one pane, one in focus; as many are drawn as fit.
struct Path<P> { /* part 1's row, of pages */ }

struct Desk<P> { panes: /* part 1's tree, whose leaves are paths */, left: Vec<Path<P>> }

fn open<P: Home>(desk: Desk<P>, app: P) -> Desk<P>;
```

`left` holds where you were in each application that is on no pane, at most once each. `open`:

1. If a pane shows the application, that pane takes the focus.
2. Else the focused pane shows the application as you left it, or its first page. What the pane showed goes to `left`.

A pane's application is that of the first page of its path. A link from Mail to a day in Calendar adds the day to Mail's path, so Back and the crumbs lead to the message. A page that is already in the path takes the focus and is not opened again. A path comes back from `left` whole.

**A link never leaves its path.** This is the main case: an item in Calendar, its message, then the talk about it. If the message also stands in Mail's pane, the link still opens it beside the item, and a wide window may show the message twice. An earlier text of this note sent the focus to Mail's pane there. On a phone that takes the item's path off the screen, and the crumbs no longer lead to the item. The rule "once on the desk" was wrong; today's `tiles` does not have it either, because it looks for the page in one workspace only (`shown` in `act.rs`), and the host tells two tiles with one page apart by their ids.

`left` is kept on the device with the desk and is not in the address. Back reads the desk's panes from the address, and an application that this takes off the desk goes to `left`.

A line inside a path comes back where it was. If the pane is narrower now and the line would be outside it, the line is opened by part 1's rule.

## The laws

- Any page can stand beside any other.
- A page is once in a path, and an application has at most one path, on the desk or in `left`.
- A link adds to the path in focus, or moves the focus within it. It changes no other path.
- After a link, Back gives the pages and the focus of before.
- `open(a)` twice is `open(a)` once.
- `open(a)` moves no line between panes. Only the content of one pane changes.
- `open(b)` then `open(a)` gives the desk with `a` where you were in it, if `a` had the focus and `b` was on no pane.
- With one desk, nothing on the screen speaks of desks.

The second law costs a behaviour. Today a press on the application you are in goes to its first page. Then the same button means two things, and a double press loses your place. The crumb at the left of the row goes to the first page.

## What each press does

| Press | Phone | Wide, one desk | Wide, with a second desk |
|---|---|---|---|
| The button of the application in focus | Nothing | Nothing | Nothing |
| The button of one on another pane | That pane fills the screen | That pane takes the focus | The same, on this desk only |
| The button of one that is on no pane | It fills the screen, where you were in it | The focused pane shows it, where you were in it | The same; the other desk does not change |
| "Beside…", then an application | Not shown: no room | A new pane after the focused one; shown while one more fits | The same |
| "Close Today", at the head of a pane | The neighbour fills the screen. Shown while the desk has two panes; a pane out of sight is brought in by its crumb first, so two presses | The neighbour takes its room; shown while the desk has two panes | The same |
| A crumb | That page; no page is closed | That page; no page is closed | The same |
| A link | That page, after this one | That page, beside this one | The same |
| Back | Where you came from | Where you came from | Where you came from, on the desk it was on |
| A desk's name | There is none | There is none | That desk, exactly as you left it |

## One row, two widths

A path is one row of pages, and a window shows a part of it. The phone and the wide window differ in how much they show, and in nothing that is kept.

- **What is drawn:** the longest run of neighbouring pages that holds the page in focus and in which each page has its least size. Of two runs of one length, the one that reaches further after the focus. This is the rule of `walk.rs` today. The desk applies it to its panes first, and each drawn pane then to the pages of its path. On 412 px the run is one page; in 1440 px it is the inbox and the message.
- **What is not drawn** is a name in the row of crumbs, in its order in the row.
- **Moving along it on a phone:** a crumb goes to its page and closes nothing, so the message is still there after a look at the inbox. Back goes to where you came from. After a link that is the page before, and the page the link opened is gone, because the address before did not have it; Forward brings it again.
- **No swipe of our own.** On many phones a swipe from the edge is already the browser's Back. A swipe inside a page would take the scroll of a wide table. A crumb does the same with one press. A swipe would only move the focus, so it can be added later and nothing that is kept changes.
- **Turning the phone writes nothing.** The run is computed from the row, the focus and the window's size. Turned to 732 px, the phone shows two pages if both have their least size; turned back, it shows the page in focus, and the row and its lines are what they were.

## The states a person can be in

For `n` applications:

| | Today | One desk | `d` desks |
|---|---|---|---|
| Arrangements that are kept | `n`, one per application | 1 | `d` |
| Results of a press on an application's button | 2: go there as left, or go to its first page | 1: be there, as left | 1 |
| What can stand beside another application's page | Pages declared pinned | Any page | Any page |
| Where a press on a button can land you | One place | One place | One place, but which desk's depends on where you are |

## Does the second desk earn its place?

No, not in the first build.

- What a person collects by hand on a second desktop of a window manager, a path collects by itself. The item, its message and the talk about it stand together because each was opened from the one before. Nobody makes, names or tidies that group. It leaves the screen whole when another application is opened, and `left` brings it back whole.
- It saves presses only for a person who goes back and forth between two arrangements of two panes. With one desk that takes about three presses each way; with two it takes one. I have no evidence that anybody here does that.
- It costs everybody a second row of names, a way to name, make and remove a desk, and the question "on which desk did I leave it?".
- Nothing is lost by waiting. Every act is a function from a desk to a desk, so desks can be put side by side in one more zipper later, and no act changes.

**Where the path is not enough:** two applications that belong together, side by side, such as Mail with Today. No page was opened from the other, so they are two paths. Press Calendar while Mail has the focus, and Calendar stands beside Today; Mail comes back from `left` alone. The pair came apart, and it takes the presses above to make it again.

If that happens to somebody day after day, a desk with a name is not the first thing to build. The smaller step is that paths a person put side by side leave and come back together. That needs no name and no second row on the screen. It has a price too: Today would then no longer stay in sight when Mail gives way to Calendar, which it does with one desk.

## Levels, and making a pane bigger

The levels, from the outside in: desk, pane, page of the pane's path, item on the page. A few related tabs belong to a page of the path: they are alternatives at one position, of which one is drawn, and the names of the others stand above it. No page in this repository needs them, so no type is made for them. An application is not a level.

A key belongs to a level: next beside me, in, out, and a number for a sibling. This is how lazygit does it, and it is why the focus has to be a path and not one id.

Making a pane bigger fits the model and is not proposed here. It is a way of looking: `arrange` would take how many levels around the focus to draw. It is in neither the tree nor the address, so bigger and back is the same desk with every line in its place. A phone draws the same tree with one level open.

## What goes

`Pin`, `Hold`, `Release`, the docking code in `act.rs`, `Unfit::Pin`, `Unfit::Twin`, `Unfit::Root`, `switch`, `Tiles::workspace`, and the words "workspace" and "named by its page". A page that is pinned today is a page somebody puts beside another.

# Both parts

## What the person sees

Moving a line and opening a pane happen on the device. They send nothing, so they are never on their way, never wait for the box and are never refused by it.

| | Moving a line | Opening an application, "Beside…", "Close" |
|---|---|---|
| Before | A line with a grey handle | Buttons: filled is in focus, outlined is on the screen |
| Just pressed, within 100 ms | The handle is blue | The button is filled, the pane shows the page |
| On its way | The line is under the pointer, and both panes are laid out at each frame | The page's own waiting state, inside its pane |
| The box is out of reach | The same | The pane opens; the page says what it says today |
| Refused | The line stops at a pane's least size. No words | "Beside…" is absent where no pane fits. No words |
| Done | The handle is grey, the line stands | The focus is in the pane |
| Undone | Escape during the drag; after it, a drag back, which 1/4 to 3/4 make exact | Back |

## How the people named would take it

- **Conal Elliott** asks what a layout is before how a drag works: a partition of the square, and a window is a scale. Weights fail there, because no act on them means "this line".
- **Edward Kmett** sees a zipper of zippers and a map from lines to places. The laws of a drag are those of assignment, so they need no proof for each act.
- **Jesse Duffield** wants each key to belong to the level in focus, and a bigger panel to be a way of looking.
- **The authors of i3 and XMonad** never name a workspace after a program. XMonad's `StackSet` keeps a window once; the desk keeps an application's path once.
- **Alexis King** asks for wrong states that cannot be written: a line too many, a row in a row, a pane without a page.
- **Justin Le** would build the pane's path and the desk from the same row, as part 2 does.
- **The Rust maintainers** want a `Place` that cannot be mixed with pixels, one function in place of three, and no builder.

## Before adding a concept

| | `Place` and `stand` | `Path` and `Desk` |
|---|---|---|
| What does it mean? | A number in the unit interval; what a window can show of it | The pages you came through; where panes stand |
| Is it there already? | No: a weight is a part of a sum | Half: a workspace is a path with a name. The path stays, the name goes |
| What law? | Those of assignment | `open` twice is once |
| By construction? | One line between two panes, one axis for each depth. The order of a row's places stays a check | An application cannot be in the tree. "A page once in a path" and "one path for an application" stay checks |
| What goes? | Weights and every rule that corrected them | Pins, docking, the name of a workspace |
| Whose words? | "Line", as the page's own style has it (`tileline`) | "Desk" and "pane" for "workspace" and "tile" |

## The two simplicities

**For the person.** Simpler: a drag does what the hand did; a button has one meaning; anything can stand beside anything. More complicated: a wide window has the button "Beside…", and a press changes the pane in focus, so it matters which pane that is. The filled and the outlined button say it.

**For the code.** Simpler: the rule for sizes is said once; the host's guess goes; a pinned page is no case. More complicated: the reader has to hold in mind that a kept place and a drawn line can differ in a small window, and that a drag there writes the drawn ones. A page's author no longer has to know what a pin is.

## The order of the work

1. `Place`, `Row`, `stand`, `Slide` and their laws in `tiles`; then `tileshost`, the host's drag, the press area, and every example with a line. One pull request.
2. `Path`, `Desk`, `open` in `tiles` and the demo. One pull request, after the first is merged. Beside the laws stands one whole journey in the demo, at 412 and at 1440 px: open an item in one application, its message in another, then the talk about it; each page is in the path of the item; Back, twice, leads to the item. It runs a second time with the message already open in a pane of its own. If the code shows that the model is wrong somewhere, this note says so and the work stops there; no special case is added to keep the model.
3. Each application takes a new revision in its own repository, and strips its kept addresses there.
