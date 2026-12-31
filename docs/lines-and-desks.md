# A line is a thing you move, and an application is not a desk

A design note for `crates/tiles`, `crates/tileshost` and the host in `web/src/prosopon/tiles.ts`. Part 1 is about the line between two panes. Part 2 is about applications and the desk, and builds on part 1. Both were built. `crates/tiles` has since taken the form of [`windows.md`](windows.md), which says there what of this note stays, and the page and its host draw that form. The pictures of part 1 were taken from the page of `crates/prosopon-tiles` as it was then, except the last one. That one and the pictures of part 2 are drawn: [`lines-and-desks/drawings.typ`](lines-and-desks/drawings.typ) makes them.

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
| ![Today fills the screen, with Close Today at its head and the message named above it](lines-and-desks/10.png) |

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

In 1440 px, the first line of two is dragged to the left.

![Before: 352, 704 and 352 px](lines-and-desks/page-before.png)

![During: the line is under the pointer and its handle is blue: 292, 764 and 352 px](lines-and-desks/page-during.png)

![After: 292, 764 and 352 px](lines-and-desks/page-after.png)

The third pane is 352 px wide in all three. With weights the same drag also changed the third pane, although nobody touched it.

A tall window, 620 by 1300 px, draws a row that runs across as a column, because its panes do not fit side by side:

![The panes one above the other](lines-and-desks/page-tall.png)

The phone, 412 wide, looks as it did before part 1. Three of its pages were compared with the pages before the change, and the pictures are the same byte for byte. One of them:

![The notes above the outline, with the line between them](lines-and-desks/page-412.png)

The line and its press area for a finger, four times their size, drawn. The shade is for this drawing; the screen shows the line and the handle alone.

![A press area of 44 px around a line of 1 px and a handle of 4 px](lines-and-desks/09.png)

# Part 1: the line

## What it means

A layout is a partition of the unit square, and a window is a scale that takes the square to pixels. A line is a number in the square. Panes are what lies between lines; no pane has a size of its own.

Weights say something else: each pane's size is its weight over the sum of all weights, so one assignment changes every quotient. No correction to the drag repairs that, because the fact the person set ("this line stands here") is not in the state.

## The types

```rust
/// Where a line stands: a fraction of the desk's whole width, or height, in parts of 5040.
pub struct Place(u16);

/// Two panes or more, a line between each two, one pane in focus.
pub struct Panes<L> { focus: Pane<L>, sides: Sides<L> }
pub enum Sides<L> { Before(Side<L>), After(Side<L>), Both(Side<L>, Side<L>) }
pub struct Side<L> { near: (Place, Pane<L>), far: Vec<(Place, Pane<L>)> }

/// A row in a row runs along the other axis, so only the outermost row names its axis.
pub enum Pane<L> { Leaf(L), Cross(Box<Panes<L>>) }
pub enum Tree<L> { Leaf(L), Row(Axis, Panes<L>) }
```

- **5040** is divisible by every number from 1 to 10, so thirds and quarters are exact. A place taken from a pixel gives that pixel back in every window up to 5040 px. A turned row has a smaller bound; see (b).
- **The fraction is of the desk, not of the row that holds the line.** When an outer line moves, the lines inside the panes beside it stay where they are on the screen.
- **Panes and places alternate in the type**, so a row cannot have a line too many or too few, a row of one pane cannot be written, and `Unfit::Single` is gone. The type is called `Panes` because `Row` is already the row of crumbs.
- **The axis is not written below the top.** A row across holds rows down, and those hold rows across.
- **Until part 2 the root is tabs, always.** It chooses the workspace and has no lines. Every host here had such a root. A root that fits, which drew workspaces side by side, and tabs inside a row were written only by tests, and both are gone; `Fit` is gone with them.
- **A line has no width in the meaning.** It is centred on its place and takes half its gap from each side. The price: of three equal thirds, the middle pane is 8 px narrower (472, 464, 472).

## The one general piece

```rust
/// Where the lines of a row are drawn: each at the pixel of its place, unless a pane would be under its least size.
/// `leasts` has one length for each pane, with its half of the gaps, and `drawn` is the pixels the row has.
fn stand(at: &[Px], leasts: &[Px], drawn: Range<Px>) -> Vec<Px>
```

A `Scale` takes a place to its pixel: a part of the desk over a length of pixels. The desk has one, and a turned row has its own.

It walks the lines once forward, pushing each to at least the least size after the one before, and once backward, pulling each to at least the least size before the one after. Where every pane has room it changes nothing.

The state keeps the places a person asked for, in order; `stand` says what this window can show of them. `stand` replaced `apportion`, `Split::stops` and `binds`. How many panes are drawn is decided from their least sizes before, and no place changes it.

A drag starts from the picture in front of the person. If the window is so small that some lines of the row are displaced, the drag first writes those where they are drawn, and then the one that moved. So what you see while you drag is what is kept. A drag that ends where it began writes nothing.

## The laws

| Law | Why it holds |
|---|---|
| A move changes the two panes that touch the line | It writes one place; every other line of the row is at the place where it is drawn, or is written there first. Inside the two panes, a turned row is scaled with its pane, and a row that got more room may show more panes |
| A move to where it stands changes nothing | The rule above: such a drag writes nothing |
| Two moves of one line are the last one | Assignment |
| Moves of two lines commute, where neither is stopped by the other line or passes it | They write different places |
| A pane never goes under its least size; the line stops and does not push | The drag's range ends at the next drawn line that runs the same way, less the least size of what is between |
| Open then close is what was there before, where the open added a pane | The new pane stands after the focused one, with one line between them. A close gives the pane's room to the pane before it, so that line is the one that goes. No other place is written |
| A tree reads its own address as itself: `parse(print(t), &t) == t`, lines included | The address and the tree have the same rows, so every line of the tree is found again |
| Another window size and back is the same layout | A window size writes nothing |
| One layout has one spelling | Rows are flat, the axis alternates, and a row's places are in order |

The laws were tests in `crates/tiles/tests/laws/`, over random trees that are nested, turned and squeezed, until the desktop of [`windows.md`](windows.md) took their place. Four things to know about them:

- **Commuting has a condition.** In 1440 px with a least size of 200, move the first of the lines at 480 and 960 to 900, then the second to 1200: the first stops at 760. In the other order it reaches 900. "It stops and does not push" makes this so.
- **A drag in a small window can cost the wide layout something.** Lines that the small window displaced are kept where the drag found them. The other choice is to leave their old places in the state; then a line nobody touched can jump during the drag, and the dragged line can miss the pointer. I tried that first, and it did both.
- **A grid of two by two has two spellings, on purpose.** Two columns of two have one long vertical line; two rows of two have one long horizontal line. They look alike until you drag.
- **An open does not always add a pane.** With `Beside::Replace` it closes the pages after the focus; at the policy's bound, and for a page of the same kind, it takes the focused pane's place. This is as today, and there a close is not its undo.

## The questions

**(a) A row inside a row that runs the same way.** It cannot be written. Where closing a pane would leave one, its panes and lines join the row around it. Places are fractions of the desk, so joining rewrites no place and moves nothing on the screen.

**(b) Panes that do not fit.** The tree keeps them and their lines. The window is drawn as if they were closed: their room goes to the drawn pane before them, else to the one after. A line that is still drawn stands at its fraction. When the room is back, so is the layout.

- A drag may pass the place of a line that is not drawn, or of one in a turned row, which is not drawn at its place. That line then takes the same place, and the pane between gets its least size when the room is back. Its old place is forgotten. The other choice is a line that stops at something nobody can see.
- A row can be turned, when the window is tall and two panes fit only one above the other. Then the part of the desk the row spans is scaled to the pane it has: a line in the middle of its row stays in the middle. It is scaled by the part the whole row spans, also when some of its panes are not drawn.
- **A turned row can be coarser than the pixels.** A row that spans a quarter of the desk has 1260 parts. Drawn over a window of more than 1260 px, two pixels can share a part. The line then stands at most half a part and half a pixel from where it was left: in 2000 px that is less than 1.3 px. With as many parts as pixels, or more, it stands on the pixel. The law `a_dragged_line_stands_where_it_was_left` states this bound and is tried in flat rows, rows inside rows and turned rows.
- A pane that is given room can draw the row inside it another way: side by side again, or with more panes. The range of the line that gave the room can then be shorter than it was.

**(c) Settling.** The line moves as far as the pointer does, from where it was drawn at the press. A finger that takes it 20 px beside the line does not make it jump. Within 8 px of 1/4, 1/3, 1/2, 2/3 or 3/4 of the desk, or of where the drag began, it stands exactly there. In a turned row these are parts of the pane the row fills. Back where it began, the line takes the place it had and not the pixel's. 8 px is half the gap: the pull is never wider than the line's own room.

- The arrow keys go to the next of those places, and after the last one to the end of the range. Home and End go to the ends of the range. A tap on the handle goes to the next place, and from the last to the first.
- Escape during the drag puts the line back, and so does a press that the browser takes away.
- The rule is `Divider::pulled`, in Rust. The TypeScript host sends the pixel or the key.

**(d) What holds a place.**

- The tree holds it, and the device keeps the tree (`save`, `load`). The address holds none, so Back never moves a line, and a shared address says what is shown and not how wide the sender's screen was divided.
- **An act first, then its address.** What a person does on the page (open, close, move, drag) gives a tree. The host draws that tree and prints its address. When the host then reads that address against the tree it has, nothing changes, lines included. That is the law `parse(print(t), &t) == t`, and it is the reason the host may print an address without places. A drag changes no address at all.
- **During a drag nothing is kept.** The host draws each picture from the tree at the press, and keeps the last one when the line is let go. A page that comes into sight only because of the drag, and was not running, is blank until then.
- `parse(address, &present)` is for an address that comes from outside: Back, a link, a paste. If a row has as many lines as the row at the same position in the present tree, it takes all their places. If not, a line is kept where the two pages beside it, else the page before it, else the page after it, stands at a line now. Any other line is opened by the opening rule.
- So the README's law that `print` and `parse` keep the whole tree became: the whole tree but its lines. After a close and Back, the line of the pane that returns stands where the opening rule puts it.
- **Which line goes when a pane is closed.** The pane before takes the room, so the line before goes. The first pane has none before it: its room goes to the pane after, with the line after. An open puts the new pane after the focused one, so a close right after an open removes the line that the open made.
- **The opening rule.** A new line opens where the person last put a line between these two kinds of page along the same axis, if that is inside the pane being split; else by the two pages' declared shares. A line that opens moves no other line. The axis belongs to the key because a place across says nothing about a place down.
- **What the device keeps.** The memory for the opening rule is one number for two kinds and an axis. It is in the same value as the tree (`Saved { panes, left, habits }`), so there is one `save`, one `load` and no second store.
- `tileshost::Shares` is gone, with its guess. It existed because the tree did not hold what the person set, and it recognised a row by its kinds of page. That guess set lines that stand. The memory above sets only a line that is new.
- **Kept addresses.** Each application strips the weights from its kept addresses once, in the pull request that takes the new `tiles`: after the `~`, it deletes the digits that follow a `(` or a `,`. No second reader stays. An old address with weights that arrives later opens its head page, because `parse` is total. This repository keeps no such address.

**(e) A line a finger can take** (the row `tilehandle` of the plan)**.** The line keeps its look: 1 px, and a handle of 4 by 44 px. One style of `components.css` makes the part that takes a press `--tap` wide, 44 px, along the whole line, where the main pointer is a finger. A line that cannot move keeps the gap. The area reaches 14 px into each pane; a page's text starts at 16 px. With a mouse the press area stays the 16 px gap, because 14 px more would cover the scroll bar of the pane before it. A scroll that starts within those 14 px takes the line instead of the page: that is the price for a finger.

## What went

| Gone | Because |
|---|---|
| `apportion.rs` (72 lines), `Split::stops`, `binds` | `stand` |
| `Share` in the tree, the address and `Act::Resize`; `Policy::steps` | The act is `Slide { before, after, to, others }`; `others` are the lines the window displaced |
| `Tiles::reshared` and `tileshost/src/shares.rs` (124 lines) | The tree holds what the person set |
| `Stop` in `tiles`, `Notch` on the wire, and `nearest`, `stepped`, `snap` in `tiles.ts` | The wire carries the line's range and where it is drawn, and takes a `Pull`: a pixel or a key |

`Move` swaps what two neighbouring panes hold, and the line between them stays. `Put` is a close and an open, so a pane put away and put back has two new lines.

`Page::share` stays as what a page declares about its first width. Nothing else reads it.

# Part 2: the application and the desk

This part describes what is built today. [`windows.md`](windows.md) is the design that takes its place.

## What it means

Three facts were one value before this:

- An **application** is what can be shown. It is the end of a page's `home` chain, which every page already declares. It is a name of something to open and has no place in the tree.
- A **desk** is where things stand: rows, lines and panes.
- The **focus** is where you are: the pane, the page in it, the item on the page. It decides what a key does.

A workspace was all three, named by its page. So each application had its own arrangement, one workspace was drawn at a time in every host here, and a page had to be declared pinned to stand beside another application's.

## The types

```rust
/// The pages you came through in one pane, one in focus; as many are drawn as fit.
enum Path<T> { One(T), Row(Panes<T>) }

enum Pane<L> { Path(Path<L>), Cross(Box<Panes<Pane<L>>>) }
enum Tree<L> { Path(Path<L>), Row(Axis, Panes<Pane<L>>) }

struct Desk<P: Page> { panes: Tree<Leaf<P>>, left: Vec<Path<Leaf<P>>>, /* policy, habits, next id */ }

fn open<P: Home>(desk: Desk<P>, page: &P) -> Desk<P>;
```

`left` holds where you were in each application that is on no pane, at most once each. `open`:

1. If a pane shows the application, that pane takes the focus.
2. Else the focused pane shows the application as you left it, or its first page. What the pane showed goes to `left`.

`page` may be any page of the application. A path runs across, and each page keeps one id for as long as it is on the desk or in `left`. A pane's application is that of the first page of its path. A link from Mail to a day in Calendar adds the day to Mail's path, so Back and the crumbs lead to the message. A page that is already in the path takes the focus and is not opened again. A path comes back from `left` whole.

**A link never leaves its path.** This is the main case: an item in Calendar, its message, then the talk about it. If the message also stands in Mail's pane, the link still opens it beside the item, and a wide window may show the message twice. An earlier text of this note sent the focus to Mail's pane there. On a phone that takes the item's path off the screen, and the crumbs no longer lead to the item. The rule "once on the desk" was wrong. The host tells two tiles with one page apart by their ids.

`left` is kept on the device with the desk (`save` and `load`) and is not in the address. Back reads the desk's panes from the address, and an application that this takes off the desk goes to `left`.

A line inside a path comes back where it was. If the pane is narrower now and the line would be outside it, the line is opened by part 1's rule.

## The laws

- Any page can stand beside any other.
- A page is once in a path, and an application has at most one path, on the desk or in `left`.
- A link adds to the path in focus, or moves the focus within it. It changes no other path.
- After a link, Back gives the pages and the focus of before.
- `open(a)` twice is `open(a)` once.
- `open(a)` moves no line between panes. Only the content of one pane changes.
- A close and then the application's button gives its path back, with the page and the focus of before.
- `open(b)` then `open(a)` gives the desk with `a` where you were in it, if `a` had the focus and `b` was on no pane.
- With one desk, nothing on the screen speaks of desks.

They were tests over random desks and random acts in `crates/tiles/tests/laws/`, until the desktop of [`windows.md`](windows.md) took their place. The last is not one of them: no type has a name for a desk, so nothing can draw it.

That `open(a)` twice is `open(a)` once costs a behaviour. A press on the application you are in went to its first page. Then the same button meant two things, and a double press lost your place. The crumb at the left of the row goes to the first page.

## What each press does

| Press | Phone | Wide, one desk | Wide, with a second desk |
|---|---|---|---|
| The button of the application in focus | Nothing | Nothing | Nothing |
| The button of one on another pane | That pane fills the screen | That pane takes the focus | The same, on this desk only |
| The button of one that is on no pane | It fills the screen, where you were in it | The focused pane shows it, where you were in it | The same; the other desk does not change |
| "Beside…", then an application | Not shown: no room | A new pane after the focused one; shown while one more fits | The same |
| "Close Today", at the head of a pane | The neighbour fills the screen, and Today's path goes to `left`. Shown while the desk has two panes; a pane out of sight is brought in by its crumb first, so two presses | The neighbour takes its room; shown while the desk has two panes | The same |
| A crumb | That page; no page is closed | That page; no page is closed | The same |
| A link | That page, after this one | That page, beside this one | The same |
| Back | Where you came from | Where you came from | Where you came from, on the desk it was on |
| A desk's name | There is none | There is none | That desk, exactly as you left it |

## One row, two widths

A path is one row of pages, and a window shows a part of it. The phone and the wide window differ in how much they show, and in nothing that is kept.

- **What is drawn:** the longest run of neighbouring pages that holds the page in focus and in which each page has its least size. Of two runs of one length, the one that reaches further after the focus. This is the rule of `walk.rs`. The desk applies it to its panes first, and each drawn pane then to the pages of its path. On 412 px the run is one page; in 1440 px it is the inbox and the message.
- **What is not drawn** is a name in the row of crumbs, in its order in the row. A page goes by its own name and a pane by its application's, so a letter in a pane out of sight is not mixed up with the same letter in the path you are in.
- **Moving along it on a phone:** a crumb goes to its page and closes nothing, so the message is still there after a look at the inbox. Back goes to where you came from. After a link that is the page before, and the page the link opened is gone, because the address before did not have it; Forward brings it again.
- **No swipe of our own.** On many phones a swipe from the edge is already the browser's Back. A swipe inside a page would take the scroll of a wide table. A crumb does the same with one press. A swipe would only move the focus, so it can be added later and nothing that is kept changes.
- **Turning the phone writes nothing.** The run is computed from the row, the focus and the window's size. Turned to 732 px, the phone shows two pages if both have their least size; turned back, it shows the page in focus, and the row and its lines are what they were.

## The states a person can be in

For `n` applications:

| | Before | One desk | `d` desks |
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

These went: `Pin`, `Hold`, `Release`, the docking code in `act.rs`, `Unfit::Pin`, `Unfit::Twin`, `Unfit::Root`, `switch`, `Tiles::workspace`, and the words "workspace" and "named by its page". A page that was pinned is a page somebody puts beside another. `tileshost` lost `Stands::Back` with them: a crumb of the page before went back in the browser's history, which closes the page after it, and a crumb closes nothing.

**A page that follows the focus.** One application docked a page about whatever page had the focus, and changed its address with `Hold` each time the focus moved. The page becomes an ordinary application in an ordinary pane, and it reads the focus as an input. It is about *the last page in focus that is not its own*. The application keeps that one value beside its other state; the tree and `open` have no rule for it, and the pane's address does not change. The outline of `crates/prosopon-tiles` is such a page.

| | What the person sees |
|---|---|
| "Beside…" and its name are pressed | A new pane after the focused one, about the page the person was on |
| The focus moves to another page | The pane stands still and shows what it says about that page |
| The focus moves into the pane itself | It keeps the page it was about. A person can read, press and type in it |
| The page it was about is closed | It keeps that page until another one has the focus |
| It is opened from a link, before any other page had the focus | It says that it is about no page yet |
| On a phone | Its button fills the screen with it, about the page the person came from. Back gives that page again |

Two things differ from the docked page. A link in it adds to its own path, where the page opened beside the page before it. And if it has the focus and another application's button is pressed, it gives way like any pane; its own button brings it back.

**What "Close" does with the path.** The path of the closed pane goes to `left`, whole. The application's button then brings back the message you were in, not the inbox. "Close" and a press on another application's button treat a path in the same way, so nothing on the desk is lost by either.

**Closing only the message.** In a wide window one pane draws the inbox and the message, and "Close Mail" closes both; it says the application's name for that reason. No button closes the message alone, because nobody needs one:

- Another message takes its place, since the two are of one kind.
- Back, right after the link, takes it away.
- For more room for the inbox, the line between them moves.
- When the message itself is gone, because it was archived or deleted, the application closes that page: the act `Close` on a path stays, and a program may use it.

# Both parts

## What the person sees

Moving a line and opening a pane happen on the device. They send nothing, so they are never on their way, never wait for the box and are never refused by it.

| | Moving a line | Opening an application, "Beside…", "Close" |
|---|---|---|
| Before | A line with a grey handle | Buttons: filled is in focus, outlined is on the screen |
| Just pressed, within 100 ms | The handle is blue | The button is filled, the pane shows the page |
| On its way | The line is under the pointer, and both panes are laid out at each frame | The page's own waiting state, inside its pane |
| The box is out of reach | The same | The pane opens; the page says so itself |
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
| Is it there already? | No: a weight is a part of a sum | Half: a workspace was a path with a name. The path stays, the name goes |
| What law? | Those of assignment | `open` twice is once |
| By construction? | One line between two panes, one axis for each depth. The order of a row's places stays a check | An application cannot be in the tree. "A page once in a path" and "one path for an application" stay checks |
| What goes? | Weights and every rule that corrected them | Pins, docking, the name of a workspace |
| Whose words? | "Line", as the page's own style has it (`tileline`) | "Desk" and "pane" for "workspace" and "tile" |

## The two simplicities

**For the person.** Simpler: a drag does what the hand did; a button has one meaning; anything can stand beside anything. More complicated: a wide window has the button "Beside…", and a press changes the pane in focus, so it matters which pane that is. The filled and the outlined button say it.

**For the code.** Simpler: the rule for sizes is said once; the host's guess goes; a pinned page is no case. More complicated: the reader has to hold in mind that a kept place and a drawn line can differ in a small window, and that a drag there writes the drawn ones. A page's author no longer has to know what a pin is.

## The order of the work

1. Done: `Place`, `Panes`, `stand`, `Slide` and their laws in `tiles`; `tileshost`, the host's drag and the press area. One pull request.
2. Done: `Path`, `Desk`, `open` in `tiles`, `tileshost` and the demo. Beside the laws stands one whole journey in the demo (`web/e2e/tiles.test.ts`), at 412 and at 1440 px: open an item in one application, its message in another, then the talk about it; each page is in the path of the item; Back, twice, leads to the item. It runs a second time with the message already open in a pane of its own.
3. Each application takes a new revision in its own repository, and strips its kept addresses there.
