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

```rust,ignore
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

## Applications of different crates

Each application's crate implements `Application` for its page type, which gives it a name. The
author of the desktop writes an enum with one application in each case and derives `Applications`,
which `tileshost` exports. Its crate depends on `tiles` and on `tileshost`. The enum is then the
page type of the desktop: each case keeps what its pages declare, and a page prints as `/`, the
application's name, and its own print. Two applications do not compile together where they have one
name or the name of one begins the other's.

An application writes a link to its own pages as its own print, and never learns what stands beside
it: `href="#/todo/1"`. The host asks the `Stage` what that link is (`Stage::followed`, with the page
it is in), writes the desktop's address into the `href`, so that a new tab opens the page, and sends
`Press::Link` for a press, which that page's application reads (`Address::follow`). To mention a page
of another application, write `tileshost::mention(&page)` as the link: the desktop's address after a
`~`, which no print holds. A press on it is `Press::Go`. Where the desktop has no such application
the words stand without a link.

```rust
use tiles::{Address, Application, Home, Page, Px, Shape, Share, named};
use tileshost::{Applications, Dressed};

/// What a crate writes for an application of one page.
macro_rules! application {
    ($page:ident, $name:literal) => {
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub struct $page;
        impl Page for $page {
            type Kind = ();
            fn kind(&self) {}
            fn shape(&self) -> Shape { Shape::Flows { least: Px(280) } }
            fn share(&self) -> Share { Share::ONE }
        }
        impl Home for $page {
            fn home(&self) -> Self { $page }
        }
        impl Address for $page {
            fn print(&self) -> String { "/".into() }
            fn parse(s: &str) -> Option<Self> { (s == "/").then_some($page) }
        }
        impl Application for $page {
            const NAME: &'static str = $name;
        }
        impl Dressed for $page {
            type Leaf = String;
            fn leaf(&self) -> String { $name.into() }
        }
    };
}
application!(Todos, "todos");
application!(Mail, "mail");

#[derive(Debug, Clone, PartialEq, Eq, Applications)]
enum Screen { Todos(Todos), Mail(Mail) }

let mail = Screen::from(Mail);
assert_eq!(mail.print(), "/mail/");
assert_eq!(Screen::parse(&named(&Todos)), Some(Screen::Todos(Todos)));
// Both print "/", and each reads its own.
assert_eq!(mail.follow("/"), Some(mail.clone()));
```

A desktop that is kept needs its kinds as data: write `#[applications(derive(Serialize, Deserialize))]`
on the enum. A page needs no serde, since a kept desktop holds it as its address prints it. A program
whose flags are a page's address says `tileshost::Written<P>`.

## A desktop in a browser

A program says what its pages are and which program draws each, and the library does the rest. In Rust, its desk
is a desktop with the application's data and implements `tileshost::Desk`: `open`, the stage, what a page is called
(`name`) and what its program is told (`told`), what the line at the bottom offers of its own (`acts`, `does`),
what a page posts (`posted`), and, where there are any, what the device keeps (`kept`) and the applications of
Home (`applications`). `prosopon_todos::Desk` is one. An application with nothing of its own to offer, and whose
pages post nothing, takes `prosopon::Never` for both. The module then exports:

```rust,ignore
viewtree::export_element!(NotesPage = crate::Notes);
viewtree::export_element!(BarPage = tileshost::Bar<prosopon::Never>);
tileshost::door!(Door = crate::Desk);
```

with `running_kept` of this crate, and its page mounts the desktop:

```ts
await desktop.mount<null>({ Door, Bar: BarPage, running_kept, key: "notes", page: () => ({ Page: NotesPage }) })
```

`key` is the name under which the device keeps the desktop; without it the address holds all of it. `fragments`
says how an address is written in the URL, `wants` what is fetched before the first drawing and after a change, and
`page` may answer a promise, for code that is fetched.

The HTML page is the whole of this, with the program's own title and words, and needs no style rule:

```html
<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<link rel="stylesheet" href="tokens.css">
<link rel="stylesheet" href="components.css">
<title>Notes</title>
</head>
<body>
<div id="view"></div>
<div id="layers"></div>
<nav id="bar" aria-label="What you can do here"></nav>
<script type="module" src="./main.js"></script>
</body>
</html>
```

`#view`, `#layers` and `#bar` are children of `body`. The label is what a screen reader calls the line: the example with
Home says "Applications".

Two applications beside each other ([above](#applications-of-different-crates)) change only what the enum of their
pages is: the desk's `Page` is that enum, `name` and `told` match on its case (`Told` is an untagged enum of what
each is told), `applications` names both where Home is wanted, and `page` picks the program by the leaf:

```ts
await desktop.mount<Leaf>({ Door, Bar: BarPage, running_kept, page: leaf => ({ Page: leaf.type === "Notes" ? NotesPage : ClaimsPage }) })
```

`web/src/tiles` has two such pages, one of six applications and one of the
todos alone.

## A history of desktops

`entry(&act, before, &from, &to, size, &measures)` says how a host's history takes a move:
`Entry::Push` where another window or page is in sight, `Entry::Replace` where not, and `Entry::Back`
where a window closed, or a way up, leads to what the entry before shows.

## Kept as data

`save(&desktop)` answers a plain value with serde's `Serialize` and `Deserialize`, where each page is the
address it prints. `load(saved)` answers the desktop, or why it is none (`Unfit`). `kept` says which running pages a host keeps: a page goes on
where it runs, another page of the same text takes its place, and of those out of sight a number that
the host chooses stay.

## The laws

`tests/laws/laws.rs` holds the laws of `docs/windows.md` over desktops that random presses make, at
random sizes. Law 6 has no test, because `picture` takes the desktop by reference. `cases.rs` has the
note's pictures, and each case that a law names as an exception, but for two lines between the same
kinds in one window. Laws 12 to 14, of several applications, are in `crates/tiles-derive/tests/laws`.

## What it does not do

No floating point, no floating windows, no desktops beside each other, and no drawing of its own.

## Develop

`cargo test -p tiles` runs the laws and the example. After a change, run them once with
`PROPTEST_CASES=20000`. `cargo test -p tiles-derive` runs laws 12 to 14 and the example above of two
applications.
