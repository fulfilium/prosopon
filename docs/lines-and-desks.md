# A line is a thing you move

A design note on the line between two panes, which was built. `crates/tiles` has since taken the form of [`windows.md`](windows.md). The settling places, what holds a place and the press area for a finger still hold. The types, the function `stand` and the address are told here as they were then, and where the two notes differ, `windows.md` holds. The pictures of a line were taken from the page of `crates/prosopon-tiles` as it was then, and the last one is drawn: [`lines-and-desks/drawings.typ`](lines-and-desks/drawings.typ) makes it.

## The answer in short

1. A row keeps where its lines stand, as fractions of the window. It keeps no weights. A drag writes one number, so it changes the two panes that touch the line and no other.
2. A small window displaces lines when it draws them and does not write them, so the old window size gives the old layout exactly.

## The pictures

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

- **5040** is divisible by every number from 1 to 10, so thirds and quarters are exact. A place taken from a pixel gives that pixel back in every window up to 5040 px.
- **The fraction is of the split that holds the line.** A line that runs inside another is carried by `Slide`, so that it stays where it is on the screen ([`windows.md`](windows.md)).
- **Panes and places alternate in the type**, so a row cannot have a line too many or too few, a row of one pane cannot be written, and `Unfit::Single` is gone. The type is called `Panes` because `Row` is already the row of crumbs.
- **The axis is not written below the top.** A row across holds rows down, and those hold rows across.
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

**Settling.** The line moves as far as the pointer does, from where it was drawn at the press. A finger that takes it 20 px beside the line does not make it jump. Within 8 px of 1/4, 1/3, 1/2, 2/3 or 3/4 of the desk, or of where the drag began, it stands exactly there. In a turned row these are parts of the pane the row fills. Back where it began, the line takes the place it had and not the pixel's. 8 px is half the gap: the pull is never wider than the line's own room.

- The arrow keys go to the next of those places, and after the last one to the end of the range. Home and End go to the ends of the range. A tap on the handle goes to the next place, and from the last to the first.
- Escape during the drag puts the line back, and so does a press that the browser takes away.
- The rule is `Divider::pulled`, in Rust. The TypeScript host sends the pixel or the key.

**What holds a place.**

- The tree holds it, and the device keeps the tree (`save`, `load`). The address holds none, so Back never moves a line, and a shared address says what is shown and not how wide the sender's screen was divided.
- **An act first, then its address.** What a person does on the page (open, close, move, drag) gives a tree. The host draws that tree and prints its address. When the host then reads that address against the tree it has, nothing changes, lines included. That is the law `parse(print(t), &t) == t`, and it is the reason the host may print an address without places. A drag changes no address at all.
- **During a drag nothing is kept.** The host draws each picture from the tree at the press, and keeps the last one when the line is let go. A page that comes into sight only because of the drag, and was not running, is blank until then.
- `parse(address, &present)` is for an address that comes from outside: Back, a link, a paste. If a row has as many lines as the row at the same position in the present tree, it takes all their places. If not, a line is kept where the two pages beside it, else the page before it, else the page after it, stands at a line now.
- **Which line goes when a pane is closed.** The pane before takes the room, so the line before goes. The first pane has none before it: its room goes to the pane after, with the line after. An open puts the new pane after the focused one, so a close right after an open removes the line that the open made.
- **Kept addresses.** Each application strips the weights from its kept addresses once, in the pull request that takes the new `tiles`: after the `~`, it deletes the digits that follow a `(` or a `,`. No second reader stays. An old address with weights that arrives later opens its head page, because `parse` is total. This repository keeps no such address.

**A line a finger can take** (the row `tilehandle` of the plan)**.** The line keeps its look: 1 px, and a handle of 4 by 44 px. One style of `components.css` makes the part that takes a press `--tap` wide, 44 px, along the whole line, where the main pointer is a finger. A line that cannot move keeps the gap. The area reaches 14 px into each pane; a page's text starts at 16 px. With a mouse the press area stays the 16 px gap, because 14 px more would cover the scroll bar of the pane before it. A scroll that starts within those 14 px takes the line instead of the page: that is the price for a finger.

## What went

| Gone | Because |
|---|---|
| `apportion.rs` (72 lines), `Split::stops`, `binds` | `stand` |
| `Share` in the tree, the address and `Act::Resize`; `Policy::steps` | The act is `Slide { before, after, to, others }`; `others` are the lines the window displaced |
| `Tiles::reshared` and `tileshost/src/shares.rs` (124 lines) | The tree holds what the person set |
| `Stop` in `tiles`, `Notch` on the wire, and `nearest`, `stepped`, `snap` in `tiles.ts` | The wire carries the line's range and where it is drawn, and takes a `Pull`: a pixel or a key |

`Move` swaps what two neighbouring panes hold, and the line between them stays. `Put` is a close and an open, so a pane put away and put back has two new lines.

`Page::share` stays as what a page declares about its first width. Nothing else reads it.

## What the person sees

Moving a line happens on the device. It sends nothing, so it is never on its way, never waits for the box and is never refused by it.

| | Moving a line |
|---|---|
| Before | A line with a grey handle |
| Just pressed, within 100 ms | The handle is blue |
| On its way | The line is under the pointer, and both panes are laid out at each frame |
| The box is out of reach | The same |
| Refused | The line stops at a pane's least size. No words |
| Done | The handle is grey, the line stands |
| Undone | Escape during the drag; after it, a drag back, which 1/4 to 3/4 make exact |

## How the people named would take it

- **Conal Elliott** asks what a layout is before how a drag works: a partition of the square, and a window is a scale. Weights fail there, because no act on them means "this line".
- **Edward Kmett** sees a zipper of zippers and a map from lines to places. The laws of a drag are those of assignment, so they need no proof for each act.
- **Alexis King** asks for wrong states that cannot be written: a line too many or too few.
- **The Rust maintainers** want a `Place` that cannot be mixed with pixels, one function in place of three, and no builder.

## Before adding a concept

| | `Place` and `stand` |
|---|---|
| What does it mean? | A number in the unit interval; what a window can show of it |
| Is it there already? | No: a weight is a part of a sum |
| What law? | Those of assignment |
| By construction? | One line between two panes. The order of a row's places stays a check |
| What goes? | Weights and every rule that corrected them |
| Whose words? | "Line", as the page's own style has it (`tileline`) |

## The two simplicities

**For the person.** Simpler: a drag does what the hand did.

**For the code.** Simpler: the rule for sizes is said once, and the host's guess goes. More complicated: the reader has to hold in mind that a kept place and a drawn line can differ in a small window, and that a drag there writes the drawn ones.
