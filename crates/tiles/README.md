# tiles

`tiles` lays out the pages of a person's applications as windows on one desktop. A window is a place
in one application: a stretch of the way from a page up to the application's first page, with a page
in focus. A host changes the desktop only by acts, and no act reads the screen. `picture` is a
function of the desktop and a rectangle: it answers which pages are drawn, where, and what waits. On a
wide desktop a list stands beside the thing opened from it; on a narrow one the same desktop draws
the thing alone, with the names above it. The crate depends on `serde`, and in a browser's build on
`wasm-bindgen` and `serde_json`, and draws nothing itself. [`docs/windows.md`](../../docs/windows.md) says why each part is as it is, with pictures.

Run `cargo run -p tiles --example notes` to see two windows on a wide and a narrow desktop.

## Start

```rust
let desktop = Desktop::new(&Screen::Notes);
let (from, to) = (Screen::Notes, Screen::Note(1));
let spot = spot(&desktop, &from, size, &measures);
let desktop = act(desktop, Act::Go { from, to, spot });
let drawn = picture(&desktop, size, &measures);
```

`Screen` is the host's type and implements `Page` and `Home`.

## The model

- **A page** implements `Page`: its kind, its `Shape` (a least width, and a ratio for a page typeset to
  a fixed size), the `Share` it has of the room beside another page, and the text it is a part of.
  `Home` adds the page it is opened from, its list.
- **An application** is a page that nothing opens, and every page opened from it: `application(page)`
  is the end of the page's `home` chain. The crate holds no list of applications.
- **A window** is the page in focus and how many of the pages above it are open here. What is open
  below the focus is what each list points at, up to a page that stands in another window.
- **A page stands once.** So a page is the name of its place, and no window has a name outside.
- **A `Desktop`** is the windows in the order in which they had the focus, a binary tree that says
  which stands beside which, what each list points at, and where a person put the line between two
  kinds of page. Two desktops that mean the same are equal. `Desktop::check` says what the types leave
  open.
- **A line** (`Line`) is free, put at a `Place` by a drag, or at its end. A place is a part of what the
  line divides. The tree names no axis: that comes from the rectangle.

## The acts

`act(desktop, Act) -> Desktop` is total and keeps the desktop well formed. An act names pages. One
that is not open changes nothing, but for the page that `Go` or `Open` leads to, a line between two
kinds of page, and `Gone`, which also closes what is open below the page.

- `Go { from, to, spot }`: `to` was pressed in `from`, or is a name over it. Where it is open, it
  takes the focus. Where one of the two is on the way to the other, that window goes there. Anything
  else is a mention, and gets a window that begins at it.
- `Open { page, spot }`: from Home, or from outside: the page with the lists around it.
- `TakeOut { page, spot }`: a window of its own for a page that stands below another in its window.
- `Turn { from, to }`: the next page of the same list takes the place of this one.
- `Close(page)`: the window goes. The page is then under its list again. The only window stays.
- `Gone(page)`: the page is no more.
- `Slide`: a line goes to a place or to the edge. A host makes no `Slide` itself; it asks a line of
  the picture for one (`Divider::pulled`), for a drag, a key or a tap.
- `Swap`, and `Put { page, beside, side }`, which move a window.

`up(&desktop)` says what one level up does and which page it shows, or that Home comes.

A `Spot` says where a new window would stand, and which waiting window goes when seven wait. It is
what the person saw at the press, so `spot(&desktop, &from, size, &measures)` makes it, and the act
stays free of the rectangle.

## The picture

`picture(desktop, size, measures)` answers the windows in sight (`Shown`: its rectangle, its names and
its pages), the lines (`Divider`), and the pages that are open and not in sight.

A split runs along the longer side of the rectangle that it would have with every line in the middle,
so a drag turns nothing. A free line stands in the middle where both sides then have a comfortable
length (`Measures::easy`); one that was put stands where both sides have the least a person can pull to
(`Measures::tight`). Any other line shows one side, the one with the window that had the focus
later, so the focus is always drawn. A grey bar at the edge stands for the side that waits.

In a window the longest run of neighbouring pages is drawn that holds the focus and whose lines may
stand by the same rule, with each page's own `Shape` as the comfortable length.

`Divider::pulled(Pull)` answers the act for a drag to a pixel, for the arrow keys, for the two ends, and
for a tap. A dragged line settles on the quarters, the thirds and the half when it is let go within
half the gap of one. The lines inside a side that run the same way stand still for the eye.

## An address

`Address: Home` adds a printed form of a page. `print(&desktop)` is the page in focus and, after `~`,
the tree of windows. `parse(address, &desktop)` answers a page, which is a request to `Open` it, or a
desktop to take the place of this one. Where lines stand is not in an address: they come from the
desktop it is read on. A tree that does not read leaves its page.

## A history of desktops

`entry(&act, before, &from, &to, size, &measures)` says how a host's history takes a move:
`Entry::Push` where another window or page is in sight, `Entry::Replace` where not, and `Entry::Back`
where a window closed, or a way up, leads to what the entry before shows.

## Kept as data

`save(&desktop)` answers a plain value with serde's `Serialize` and `Deserialize`. `load(saved)` answers
the desktop, or why it is none (`Unfit`). `kept` says which running pages a host keeps: a page goes on
where it runs, another page of the same text takes its place, and of those out of sight a number that
the host chooses stay.

## The laws

`tests/laws/laws.rs` holds the laws of `docs/windows.md` over desktops that random presses make, at
random sizes. Law 6 has no test, because `picture` takes the desktop by reference. `cases.rs` has the
note's pictures, and each case that a law names as an exception, but for two lines between the same
kinds in one window.

## What it does not do

No floating point, no floating windows, no desktops beside each other, and no drawing of its own.

## Develop

`cargo test -p tiles` runs the laws and the example. After a change, run them once with
`PROPTEST_CASES=20000`.
