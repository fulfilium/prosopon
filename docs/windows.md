# Windows, applications and Home

A design note for `crates/tiles`, `crates/tileshost`, `web/src/prosopon/tiles.ts` and `crates/prosopon-tiles`. `crates/tiles` is built, and so are `crates/tiles-derive` ([below](#applications-from-different-crates)), `crates/tileshost`, its host and what the page draws at a line and over a window. The note's own example is built, with its page of one application alone and its journey as a test. Step 3 is built too: Home, the mention and the line at the bottom (`components::home`, `components::mention` and `components::bottom_line`). This note took the place of part 2 of [`lines-and-desks.md`](lines-and-desks.md), which is deleted, and of the rows of part 1 named [below](#what-changes-in-part-1). The behaviour comes from a trial that people used and approved (`origin/trial/windows`, `docs/windows/trial.html`).

## What a person has to know

1. Everything lives in one place, and the names over a window say where.
2. A window is a place in one application.
3. Pressing what is inside moves the window you are in. Pressing a mention (↗) opens a window of its own, or goes to the one that is open.
4. Home opens things, and a dot marks what is open.
5. The buttons at the bottom act on the coloured name.

## Five decisions

Each is something the code needs beyond the five sentences. The review of this note accepted all five. The reasons are further down.

1. **A window also has a page where it begins.** The deepest page and the focus do not say whether the list is open in this window or in another one. No new sentence for the person: names before the beginning are grey.
2. **The axis of a split comes from the rectangle it would have with every line in the middle**, not from the one it has now. Else a drag can turn windows that nobody touched. The trial does this.
3. **A line has three states, not two**: free, put at a place by a drag, or at an end.
4. **The map from a list to its thing also says which of the two you were in.** Else Mail cannot come back at the list for one person and at the letter for another.
5. **Opening never makes more than seven windows wait out of sight.** The eighth lets the one left longest ago go.

## The pictures

All are drawn ([`windows/drawings.typ`](windows/drawings.typ)), with the trial's invented content.

### The phone, 412 wide

| 1. A todo | 2. Its letter is pressed | 3. The line is pulled down | 4. Home |
|---|---|---|---|
| ![The todo, with Todos and its own name above](windows/1.png) | ![The letter covers the todo](windows/2.png) | ![The todo above, the letter below](windows/3.png) | ![The applications, their things, and dots on what is open](windows/4.png) |

- The grey bar under the names is a line at its end. In picture 1 the list of the same window waits behind it, in picture 2 the window of the todo.
- "Mail" is grey in picture 2: the window begins at the letter. A press on it shows the list around the letter.
- The bar shows as many applications as fit. Home has them all, and Settings.

### The window, 1440 wide

5\. One window.

![Home at the left, the list of todos, and the todo](windows/5.png)

6\. The letter was pressed. It takes half, and the todo's window is now taller than wide, so its list stands above.

![The todo's window and the letter's window](windows/6.png)

7\. From the todo, "Ask" was pressed. A third window has no room, so the talk stands over the letter, which was left longest ago. The answer changed the todo at the left.

![The talk covers the letter; the todo says Next week](windows/7.png)

8\. In picture 5, "Take out" was pressed instead. The list marks what stands elsewhere with an outline and ↗.

![The list in one window, the todo in another](windows/8.png)

## What it means

- **The tree of pages** is given by `Home::home`. A chain is the way from a page to its root.
- **A window** is a stretch of one chain with a focus in it.
- **A desktop** is a finite set of windows in the order in which they had the focus, a binary tree with those windows as leaves, and what each list points at.
- **A picture** is a function of a desktop, a rectangle and the pages' declared sizes. A phone is a small rectangle.
- **Home** is a function of the applications' things and of the set of open pages. It has no state.

A page stands at most once. So a page is a name for its place, and no window needs an id outside the crate: acts, the wire and the running pages are keyed by page.

## The types

```rust
/// A stretch of a chain: the page in focus, and how many pages above it are open here.
/// What is open below the focus is what the lists point at.
pub struct Window<P> { at: P, above: u8 }

/// `here` has the focus; `left` is the others, the one left last at the start.
pub struct Desktop<P: Page> {
    here: Window<P>,
    left: Vec<Window<P>>,
    /// A window is its place in the order of focus: 0 is `here`.
    tree: Tree<Rank>,
    points: Once<Pointer<P>>,
    habits: Once<Habit<P::Kind>>,
}

pub enum Tree<W> { Window(W), Split(Box<Split<W>>) }
pub struct Split<W> { first: Tree<W>, line: Line, second: Tree<W> }

/// It stands where the picture puts it (`Free`), at a part of its split because of a drag, or at an end.
pub enum Line { Free, Put(Place), End }

/// The child last open in a list, which is `to.home()`, and whether you were in the list or in the child.
pub struct Pointer<P> { to: P, last: Last }
pub enum Last { InList, InChild }
```

`Desktop::check` is the one place for what the types leave open, and finds six things: more windows than a desktop may have, a tree that does not hold each window once, `above` past the application, a page that stands twice, a list that does not point at the page it shows, and two places for one line. `load` and `parse` go through it. A desktop without a window, a window without a page and a window outside the order of focus cannot be written.

**Why a window has no key.** Its place in the order of focus names it, and every window has one. With a key of its own two desktops that mean the same could differ, and law 4 and law 10 would need a second sort of equality. When the order changes, the tree gets the new places in the same step. `Once` holds one value for each list, or for each pair of kinds, and its order means nothing.

**At most 32 windows.** The tree is then never deeper than a reader of kept text goes, and `check` needs no bound of its own on the depth. A press that would make the 33rd lets go the one left longest ago, also where fewer than seven wait.

**Why a window has a beginning.** Take out the ferry, then press the telescope in the list. Or take out the telescope, then press the ferry. Both times one window has the ferry as its deepest page and in focus, and one the telescope, and both chains hold Todos. The list stands with the telescope the first time and with the ferry the second. Nothing else in the two windows says which.

**Why the pages below the focus are not kept.** A press on "Todos" in `Todos › Book the ferry` moves the focus and closes nothing: the list still points at the ferry. A thing that stands in another window is not shown under its list. So Take out leaves the list alone, and × gives the thing back, without a rule for either.

**Who moves a pointer.** Only the window in which the list stands, `Turn`, and `Gone` (below). Opening a letter from a mention does not change what Mail points at. In the trial it does, and then opening and × is not exactly the desktop of before.

## The picture

One function, `picture(desktop, rectangle, measures)`.

1. **Splits.** A split runs along the longer side of the rectangle it would have with every line in the middle. A `Free` line stands in the middle if both sides then have a comfortable length along the axis (`Measures::easy`, new). A side is a rectangle and may hold several windows: asking each of them would let a window far inside decide whether two halves stand. A `Put` line stands at its place if both sides have the smallest length a person can pull to (`Measures::tight`, new). Any other line is drawn at its end. Both sizes are the host's and not the pages', so going to another page in one window never hides its neighbour.
2. **An end** shows the side that has the later window in the order of focus. So the focus is always drawn, and which side waits is not written anywhere. The grey bar is drawn where both sides could stand at the smallest size with the line in the middle; that of a line between pages that a person sent to its end, where they could stand with the line anywhere, so a page that was filled away can come back. Where they could not, Home, × and `‹` reach what waits. The bar is at the edge behind which the side waits, inside each window that touches that edge, under its names. An edge has one bar: the one of a page before the one of a window, and of windows the innermost.
3. **Pages in a window.** The longest run of neighbouring pages that holds the focus and in which each line may stand by the same rule, with each page's own `Shape` as the comfortable size. Of two runs, the one that reaches further below the focus. A grey bar takes its width from the page beside it and moves no line. That was the rule of `walk.rs`. The trial remembered the last run (`cam`); this does not.
4. **The names** are the whole chain. The one in focus has its full width as long as it fits the window, the others are cut first, and what still does not fit scrolls inside the row. This is the row `crumbsfit` of Prosopon's store.

**Why every line in the middle.** The dragged line changes the two rectangles beside it. In 1228 by 771 px the right half is 610 px wide, so two windows in it stand one above the other. Drag the line left to about 450 px and that half is wider than high: both windows jump beside each other under the hand. With the lines in the middle the axis depends on the tree and the desktop's rectangle alone, so a drag cannot turn anything, and a phone still turns everything.

![Before, after with each rectangle deciding, after as proposed](windows/9.png)

The price is in the new window: in a window that a person made wide with a drag, a mention may go below and not beside. The pages *inside* a window use the window's real rectangle. A window you make wider may put its list beside the thing, as it may show more pages today.

**Why `Free` is a state.** Two windows opened on a phone must stand side by side when the rectangle grows, so opening may not write an end. A line pulled down on a phone must hold where a line nobody touched would not. Two states cannot say both.

**A line between two pages** belongs to their two kinds and an axis (`Habit`), with the same `Line`. Its place is a part of the room of these two pages, so it means the same when a third page is drawn beside them. A `Free` one divides that room by the pages' shares (`Page::share`, as today) and not in the middle. "Fill" puts it at its end, and "Show more" takes that back: a page is filled while a line beside it is at its end. The line at the bottom offers "Show more" where the window has room for the two and draws no other neighbour of the page; while one is drawn it offers "Fill". This is the row `panelzoom`, for one window. Making a window bigger than the *other windows* does not fall out: it would write an end on every line around it and forget where they stood. That row stays open, and what it lacks is a way of looking that is not in the desktop.

## The acts

```rust
pub enum Act<P> {
    /// `to` was pressed in the page `from`, or is a name over it.
    Go { from: P, to: P, spot: Spot<P> },
    /// From Home, or from outside: a page and the lists around it.
    Open { page: P, spot: Spot<P> },
    TakeOut { page: P, spot: Spot<P> },
    /// `to` in the place of `from`: a page of the same list, or the list itself, which then points at `to`.
    Turn { from: P, to: P },
    Close(P),
    Gone(P),
    Slide(Slide<P>),
    Swap(P, P),
    Put { page: P, beside: P, side: Side },
}

/// Where a new window would stand: half of this page's window, with this line.
pub struct Spot<P> { half: P, line: Line, room: Room<P> }
pub enum Room<P> { Enough, LetsGo(P) }

/// One line, and those inside that stand still for the eye.
pub struct Slide<P> { line: Between<P>, to: To, still: Vec<(Between<P>, Place)> }
/// A line, named by a page on each side of it.
pub enum Between<P> { Windows { first: P, second: P }, Pages { axis: Axis, first: P, second: P } }
pub enum To { Place(Place), Off(Side) }
```

| Act | What it does |
|---|---|
| `Go`, one page is on the other's chain | This window goes there, and lists that come into it point at what it shows. If the page stands in another window, that one gets the focus |
| `Go`, neither is | A mention. It stands: focus. It does not: a window that begins at it |
| `Open` | It stands: focus. A page of its chain stands: that window goes there. Only something below it stands: the first window met on the way down to it shows the lists around it, and these lists now point at it. Else: a window from the root down. An application's first page opens where you were in it; any other page was asked for by name and has the focus itself |
| `TakeOut` | The focus goes one level up, and the page gets a window that begins at it |
| `Turn` | ↑, ↓, reading on in a long text, and an application's "this list points at its first thing". Onto a page that stands already it does nothing: ↑ and ↓ skip what is open, and reading past a day that was taken out leaves the list where it points |
| `Slide` | One line to a place or an end. It carries the lines inside that run the same way, at the places where they stood, so that they stand still. A free one among them is then put, since it no longer stands in the middle |

- **Another window can stand between.** A todo is in one window, a step of it in another, and Todos is in none. A press on "Todos" over the step passes the todo. The window met first goes there, here the todo's, both up and down, because the step's window would show the todo a second time.
- **An act does not read the rectangle.** The picture makes the `Spot`: half of the window along its split's axis if both halves have room for what they show, with a `Free` line. If not, and another window is drawn, half of the one left longest ago, with the line at its `End`. If this is the only one drawn, half of it with a `Free` line, which covers it because there is no room.
- **A push to the edge** of a line between two pages moves the focus to the page that stays, if it was in what you pushed away. Of a line between windows it must leave the other side in sight. If the pushed side holds the later window, the last window of the side that stays moves to just after it in the order of focus. So the focus changes only if it was in what you pushed away, and no other split shows another side.
- **A tap on a waiting line** puts it in the middle, or as near it as both sides stand.
- **`‹`** is one level up. A window that begins at a thing has no level above in it, so there `‹` closes the window, and says what comes back. The only window shows its list instead. At an application's root, `‹` is Home where Home is a button, and is absent where Home is in sight. The trial keeps for each window whether it was opened from another (`from`); this rule needs nothing kept.

## The laws

Tests over random desktops and random presses, as in `crates/tiles/tests/laws/`. The third column is the case that made me change the law. "Trial" means that I ran the case in the trial and saw it.

| | Law | Where the brief's text is false |
|---|---|---|
| 1 | A page stands at most once | True. It decides over the table: a name in the path whose page stands in another window leads *there* |
| 2 | The names are the `home` chain of the deepest page | True, by construction |
| 3 | Opening what is open changes only the focus, and what its list remembers of it (`Last`). Where a list is shown around its thing, that window begins higher, and the list points at the thing | "Nothing else that is seen": a window that waits comes in front, and on a phone that is the whole screen |
| 4 | Take out, then ×: the desktop of before, but for the focus. A mention, then ×: exactly | False when opening let a waiting window go. **Trial**: false for what Mail points at. One thing stays: whether you were in the page itself or in what it points at. Mention Mail and close it, and Mail opens at its list, for that is where you were last. The same holds for a page you take out from above it |
| 5 | An act in one window changes no other window | **Trial**: take out the ferry, press ↓ in its window. The list's window opens the ferry again, because the ferry is free. Here `Turn` moves the list's pointer too, if it pointed at the page that was turned. The list's mark moves, and its window stays. One case stays: when a window goes, by × or by the bound of seven, its thing is under its list again |
| 6 | A smaller rectangle and back is the same desktop | True: no act is made, and `picture` only reads the desktop |
| 7 | The focus is drawn | True, by rule 2 of the picture |
| 8 | A drag moves one line | **Trial**: picture 9. Six exceptions stay. A window that gets or gives room may show more or fewer pages, and the lines between its pages keep their part of it, so they move on the screen. A line between two kinds is one line, so where two windows have the same two kinds it moves in both. Where one window has two such lines, as between a page and two more of its kind below it, both move, and the drag may miss the pointer. A side that gets room may bring a window into sight that waited in it. Where four pages or more are open in one window, a line that the drag carries is put and then asks for less than a free one. So another run of pages may fit, and a page beside the line may go out of sight, also after a tap on its bar. A place is one of 5040 parts, so in a window more than about 4000 px long another line between its pages may move by 2 px or more |
| 8b | A drag back is as if nothing was dragged | True within one drag. After a second drag back the picture in this rectangle is the same, but for the pages of one window: a put line between two pages asks for less than a free one, so another run of pages may now fit. The line is put and no longer free, so a small rectangle may show both sides. If the first drag brought a window into sight, the second puts the line in front of it, and it stays in sight. A push to the edge has also changed the order of focus |
| 9 | Of the windows in sight before and after, only those inside the split that gains or loses a leaf move | "Does not move": close one window beside a pair, and both of the pair move, and may turn. And a line at its end shows the side with the later window: when that window goes, the other side may come in sight |
| 10 | A printed desktop reads back as itself | True for what is printed. Places of lines come from the present desktop |
| 11 | The order of focus has each window once | True, by construction |

## The questions

**The browser's Back.** *Back takes away your last step. `‹` goes up.* A step is a press after which another window is in sight, or other pages in one, where a window is known by the page where it begins. Pages alone are not enough: Take out in picture 5 shows the same two pages before and after, and Back must undo it. `entry` also reads the act, since ↓ changes what is in sight as a press on a thing does.

| | New entry | Back then |
|---|---|---|
| Into a thing, a mention, Home's names, Take out | Yes | What was in sight before |
| ×, `‹` or a name in the path, to what the entry before shows | No: it goes back in the history | The step before that |
| ×, to anything else | Yes | The window is there again. A line that was put beside it is free again |
| `‹` or a name, to anything else | Yes where something else comes in sight, as on a phone | The thing you were in |
| ↑, ↓, reading on, a line, the focus between windows that are both in sight | No. The entry takes the new address | |
| Home over the screen | Yes | Home closes |
| A name in Home over the screen, that brings something else into sight | It takes Home's entry | What was in sight before Home |
| A name in Home over the screen, that brings nothing else into sight | No: it goes back out of Home's entry, and the entry before takes the new address | What was in sight before the entry before |
| The first entry | | Leaves the page, as everywhere |

- An entry's address does not say where a line stands, but for one at its end. Going back keeps each where it stands now, so a line a person has since moved or put can show more or less of a window than was in sight before.
- The second row keeps the history from growing when somebody opens letters and closes them, or goes through a list on a phone. Two desktops show the same here if their windows begin and have the focus at the same pages. What a list points at does not count, and the entry takes the new one.
- `visit` in `sources.ts` looks for the nearest visit in the whole history, for a page's way back. This rule reads only the entry before, so it is a second function on the same entries.
- That Home is open is kept in the browser's entry and not in the desktop. So a reload shows Home again, and Back closes it.
- On a phone: a todo, its letter, the todo the letter names. Back shows the letter, `‹` shows Todos. In 1440 px the last press only moved the focus, so Back takes the letter away.
- After × on a window from earlier, Back opens it again. I prefer this to a × that Back cannot undo.
- An entry that names a deleted page opens it, and the page says that it is gone, as it must for an old letter.

**The address.** The head is the page in focus. After `~` come the windows and splits, in an order that needs no brackets:

```text
address := page | page "~" tree
tree    := window | ("l" | "e") "~" tree "~" tree        a line, or one at its end
window  := order "." above "." below [ "." deepest ]     order 0 was left longest ago; the page is left out where it is the head

/letter/m1~l~0.1.0._2Ftodo_2F0~1.0.0      picture 6: the todo with its list, then the letter
```

- **A bare page is a request**: `Open` that page, on the desktop this device has. So a notification and a letter hold the page's own address, and nothing in sight closes. A desktop always prints its tree, also with one window, because Back must be able to say "only this".
- **Shorter?** For several windows yes: one page for each window, where today each page of each path is written. For one window it is six characters longer.
- **Law 10.** After the head only letters, digits and `. _ ~` are used, which RFC 3986 says nobody needs to encode. In a page, every byte but a letter or a digit is written `_2F` and not `%2F`, so `_`, `.` and `~` in it are no marks. The head is the page's own print, for which `Address` gets one more line of contract: only characters that a browser leaves alone, and no `~`. The tree begins at the first `~`.
- A tree that does not read, an old one too, leaves its head: a request for that page. So does a tree that reads but would be printed otherwise, as with `00` for `0` or a head that is not the page in focus: a desktop has one address.
- Where the two trees have the same form, each line takes the place of the one that stands there now. Else only the windows that both trees have count: a line takes the place of the one that has the same of them on each side, and one that has none is free.

**Many windows on a phone.** Closing by `‹` is enough for a mention you return from. It is not enough for one you leave through Home: each stays. The smallest rule is a bound: *where seven windows wait, opening one more lets go the one left longest ago*. It holds for opening alone: a smaller rectangle can make more wait, and lets none go, by law 6. Opening then leaves as many as there were. A person sees that its dot in Home is gone. It was out of sight, and Back brings it. If its list is in sight and still points at it, the list opens it again, as after ×. The picture counts the waiting windows and names the one to go (`Room::LetsGo`), so the act stays free of the rectangle, and a window in sight goes only where the desktop has 32 windows, the most it can hold.

**Words that were typed and not sent** outlive the window. They are kept on the device by page, not by window, as one of the application's own facts (`prosopon`'s `Facts`). So they are there after the bound, after ×, after a reload, and when the host stops a hidden page to save memory (`Drawing::keep`). That last case loses them today, so leaving out only windows with unsent words would not be enough. A test holds it: type in a page, open windows until it is let go, open it again, and the words are there. The composer of the example is written in TypeScript and keeps nothing; it becomes part of the page's program.

**Two windows at once on a phone** (picture 3). It is the line of the grey bar, `Put` where it is let go. No code knows of phones. If a list of the same window waits as well, the bar pulls the list first, as in the trial.

**A thing that is deleted, or a page that ends.** The application says `Gone(page)`. A window that began at it or below it closes; in any other the focus goes to its list; the only window shows the list. The application then points the list at the next thing (`Turn`). If it was deleted on another device while it has the focus here, the page says "Deleted on another device." in its place and the application sends `Gone` when the focus has left. So nothing disappears under a finger.

**Pages read as one long text.** The library gives `Turn` without an entry in the history, and one element for all days: a page may name the text it is a part of (`Page::text`, itself by default), and two pages of one text in one window are one running page that is told where to stand. Which part is at the top is known by the page alone, which says it with `Turn`. A day that was taken out is its own page.

**A kept desktop of the old form** is refused by `load`. The device then shows, the first time, one window at the first application's first page, or the page of the address it was opened with. Where lines stood is forgotten once.

## Applications from different crates

If `A` and `B` are page types, so is their sum: `home`, `kind`, `shape`, the names and the address go by cases. The acts and the picture of `tiles` need nothing new.

**Recommended: a derive on an enum**, which the author of the desktop writes.

```rust
#[derive(Clone, PartialEq, Eq, Applications)]
enum Screen { Todos(todos::Page), Mail(mail::Page) }
```

- It writes `Page`, `Home`, `Address` and `Dressed` for `Screen`, the sum of the kinds, and `From` for each case.
- A generic `Either<A, B>` is less to build. But three applications are then `Either<A, Either<B, C>>`, their addresses depend on how somebody nested them, and a reader sees `Right(Left(_))` where the enum says `Mail`.
- **No clash.** An application's crate declares its name once (`Application::NAME`). The derive puts it before the page's print, `/mail/letter/m1`, and two cases with one name do not compile. Nor do two where one name begins the other, such as `mail` and `mailbox`: a page's print may begin with any letter, so `/mailbox` could be a page of either.
- **A link is read by its own side.** The host says from which page a link was pressed (`Press::Link`). The application of that page reads its own links (`Address::follow`), so `A`'s link to its first page is `A`'s first page. The desktop never reads it, and nothing guesses. A name over a window is an address of the desktop (`Press::Go`). A page writes a link to its own pages as its own print, and a mention as `~` and the desktop's address (`tileshost::mention`), which no print can be. A link opened in a new tab has no page to be read by, so the host asks the `Stage` for both (`Stage::followed`) and writes the desktop's address into the `href`, in one place.
- **A mention of another application** is a value and not a link text: a page of `A` with `A`'s name. So `B` needs `A`'s crate to write it, and `A`, which does not know `B`, cannot name it. On a desktop without `A` the host takes its `href` away, and it is words.

| | Law |
|---|---|
| 12 | With `i` the case for `A`: `act(i(d), i(a)) = i(act(d, a))`, and the picture of `i(d)` is the picture of `d` with `i` on each page |
| 13 | `home` never leaves its side: `i(p).home() = i(p.home())` |
| 14 | `parse(print(p)) = p` in the sum, for every page of every side |

Home may differ under law 12, since it lists more applications. In the example, one application is a crate of its own that depends on none of the others.

**One application alone** has nothing to choose between. So there is no Home, neither column nor bar, and `‹` is absent at its root. The root may be any page; only a page that has things needs to be a list. The names stay over the window, with one name at the root. The example draws this at both sizes, with a rich first page.

**A page's name may carry how it is read**: which store, or at which instant. `/todo/3?at=noon` and `/todo/3` are two pages and can stand side by side. `home` keeps the reading, so they are in two trees, with two lists. Their kinds are the same, so they share their lines. The dot of an application in Home stands for every root of its kind, whatever the reading; for that, two applications may not have roots of one kind, which the derive gives. In the head `?`, `=` and `&` stand as they are, because a browser leaves them alone in a fragment. After the head they are `_3F`, `_3D` and `_26`. Law 10 is tested with them, and with a host that hands on only letters, digits and `. _ ~ -` after the head.

## A host that is not a browser

`tiles` and `tileshost` name no browser, and stay so. A host draws rectangles and reports touches and keys. What `tiles.ts` did before, and where each part of it is now:

| In `tiles.ts` | Decision, in Rust | Placing, with the host |
|---|---|---|
| A press on a line | Tap or drag (4 px), whether it was on the handle, what a tap does | Taking the pointer, one finger at a time |
| A drag | Where the line is, where it settles, whether it goes to an end, what Escape and a lost press do | The picture that comes back, put on the screen |
| The keys of a line | Which key does what (`keyed_pull`) | Hearing the key |
| What blinks | The picture names the page | The animation |
| A press on a link, a name, ×, Home | Which act, and on which side it is read | Finding what was pressed |
| History | `Push`, `Replace` or `Back` | The browser's entries |
| Running pages | Which keep running (`kept`) | Mounting, hiding, loading before drawing |
| Scrolling | Whether the page or the window scrolls (`Scroller`) | Where a page stood, and keeping still what was pressed |
| The room | | Measuring it, once a frame |

So `tileshost` takes a touch as data and answers with a picture and perhaps an act:

```rust
pub enum Touch { Down { on: String, at: Point }, Move { at: Point }, Up, Lost, Key { on: Option<String>, key: String } }
impl<P: Dressed> Stage<P> {
    pub fn touched(&mut self, touch: &Touch) -> Answer;
    pub fn pressed(&mut self, press: &Press) -> Option<Step>;
}
```

A `Stage` is a desktop on a screen of some size, which is also told where Home stands there (`HomeStands`: nowhere, over the windows on a button, or beside them), with the desktop of the history entry before, whether Home is over it (`Front`) and the hand at a line. `on` is the key of a line: the pages where the windows on its two sides begin, so it stays the same when the focus moves. Escape is a key, and is heard wherever the keyboard is. The hand is the press that is going on. It is not in the desktop and is not kept, and a change of the desktop or the size lets it go. A press that went further than 4 px stays a drag when it comes back, so a drag can be undone by dragging back. `Point` is a place on the screen here. No host without a browser is part of this work.

## The parts

| Part | What the application gives | What is there already |
|---|---|---|
| **Home**, where there are two or more | The applications: page, name, count, a few things. The set of open pages comes from the picture | `components::home`. A name does not say which application you are in |
| **Names over a window** | Each page's name | `Drawing::windows`, and `.names` in the look |
| **Mention** | The words, the page, and what is behind it | `components::mention` |
| **The line at the bottom** | An `Offers` for the page in focus | `components::bottom_line` draws it. `tileshost`'s `Standing` says what of `‹`, ↑, ↓, Take out and Fill there is, and adds that to the application's own with `Offers::then` |

Home is a column where the screen is wider than high, else a bar whose first button shows the same column over the screen. An application shows as many things as it gives, in the order it gives them. An open page that is not among them takes the place of the last one that is shut, so the others stay where they are, and a name below moves only where more of its pages are open than that. In the line at the bottom, the name goes first when room is short, then "1 of 7", then the actions that do not fit go to a second line.

The line has a button for each action and no other. So `‹` is a button where it goes somewhere: to a level above, or to Home where Home comes over the windows. While Home is over them, nothing of the page is offered, and no key of it does anything; the line keeps its height. ↑ and ↓ are the keys of a list that has the focus. On a thing they scroll the page, as everywhere, and J and K turn it; the buttons say ↑ and ↓ in both.

## What becomes of what is there

| Now | Then |
|---|---|
| `Desk`, `Policy`, `Beside` | `Desktop`. The bound is a `Measures`; what a link does with later pages has no meaning left |
| `Path`, `path.rs`, `Desk::left` | `Window` and `points` |
| `Tree`, `Panes`, `Side`, `Sides`, `Pane`, `Axis` in the state (`panes.rs`, `tree.rs`) | `Tree` and `Split`. `Axis` stays in the picture |
| `Act::Link`, `Act::Focus` | `Go`, `Open` |
| `Act::Open`, `Act::Beside`, `open.rs` | `Open` |
| `Act::Leave`, and `Act::Close` on a path | `Close`, `Gone` |
| `Act::Move(Dir)`, `Act::Put` | `Swap`, `Put` with a side; the axis cannot be chosen, and the lines of the picture name the neighbours |
| `Act::Slide`, `Divider::pulled`, `Place`, the settling places | Stay. A place is a part of its split, and lines are named by pages |
| `Habit`, `opening.rs` | `Habit` stays for lines between pages; the opening rule goes |
| `Id`, `Leaf`, `by_key`, `counterpart` in `entry.rs` | Go. A page is the key |
| `arrange.rs`, `arranged.rs`, `walk.rs`, `needs.rs` | `picture` |
| `address.rs`, `escape.rs` | The grammar above |
| `running.rs` | Stays, keyed by page |
| `Saved`, `save`, `load`, `form.rs` (`Unfit`) | `Saved` has the desktop's fields, unchecked. `Unfit` names what `check` finds |
| `entry.rs` | `Entry` gets a third case, `Back`, and `entry` also reads the desktop of the entry before |
| `parse`, `go` in `address.rs` | One reader: a page to `Open`, or a desktop |
| `home.rs`, `Page::share`, `Shape`, `told.rs`, `read.rs` | Stay. `read.rs` reads the new wire |
| `Page::opens`, `Opens` | Go: where a page opens is the `Spot` |
| `tileshost`: `App`, `Stands`, `Closes`, `Undrawn` | `Drawing { windows, lines, open, out }` |
| `tiles.ts` | The placing of elements stays. Its decisions move to `tileshost` ([above](#a-host-that-is-not-a-browser)) |

### What changes in part 1

Part 1 of [`lines-and-desks.md`](lines-and-desks.md) is what is left of that note. "The fraction is of the desk" became "of the split"; "A row in a row cannot be written" went, since a line that runs inside another is carried by `Slide`; its rule for panes that do not fit became the picture's rule 1; "the opening rule" went. Lines, settling, the press area for a finger, and "a drag is drawn from the desktop at the press and kept when it is let go" stay.

### What another program changes

`Act::Link` to `Go`, buttons of applications to Home, "Beside…" and "Close" deleted, `Policy` and `Page::opens` deleted, kept desktops dropped, kept addresses cut at `~`. An application that docked nothing changes no page.

## What the person sees

Everything happens on the device. Nothing is sent, so nothing is on its way, is kept for later or is refused.

| | A press that opens or moves | A line | × |
|---|---|---|---|
| Before | A thing, or a link with ↗ and what is behind it | A grey handle | × at the end of the names, absent on the only window |
| Just tapped | The page stands, its name is coloured | The handle is blue | The window is gone |
| Where it was open | Its window comes, and blinks once | | |
| No room | The new window covers the one left longest ago; the grey bar shows that something waits | At its end the line becomes the grey bar | |
| The page itself is still loading, or the box is out of reach | The page says so inside its window | | |
| Undone | Back | Escape, or a drag back | Back |

A page whose code cannot be loaded says so in its own tile, in the application's words (`Spec.unloaded`), and the other windows stay as they are. Such a page is not running. The next drawing that wants it anew loads it again: its link or button pressed, Back and Forward, or the page coming back into sight. A circuit that cannot start at all is the application's to say, because there is no desktop to draw.

The keys are the page's in focus. A press in a page gives it the focus, and then does what it does: where a link or a button leads has the focus after it, and a button that leads nowhere leaves the focus on its page. Tab into a page gives it the focus too. A click while words of the page are selected, as the one that ends a drag over them, gives none. A page that leads later, after an answer, moves the focus then.

A page that a held line has come to is loaded while the line is held, and is drawn as soon as it has come. A line held while the windows drawn are still loading shows that once they have come. No running page is let go while a line is held. When the line is let go, or Escape puts it back, the rule for running pages says what keeps running (`tiles::kept`).

## Before adding a concept

| | `Window`, `points` | `Line` | `Spot` |
|---|---|---|---|
| Meaning | A stretch of a chain; the child a list has open | Who put it, and where | What the person saw when they pressed |
| There already? | Yes: `home`. The path only lost it by collecting | Two thirds: a place, and "does not fit" | `Slide` carries a picture's facts in the same way |
| Law | × after Take out is the identity | Resize writes nothing | An act is a function of desktop and data |
| By construction | No page off its chain | No list of hidden windows | No act can ask for the rectangle |
| What goes | `Path`, `left`, `Leaf`, `Id` | Rows with an axis, the opening rule | `Policy::beside`, `Act::Beside` |

- **Simpler for the person:** one press has one meaning, nothing is taken away by opening, no "Beside…". **Harder:** there are more windows, and one can wait out of sight. The bar, the dot and the bound of seven answer that.
- **Simpler in the code:** no row of pages, no ids, one rule for lines of both sorts. **Harder:** what is open below the focus is computed, so a reader must know that lists point.

Conal Elliott would start from the picture as a function and find that Home is one too. Edward Kmett would see that the pointers are a zipper's memory of the way down. Alexis King would ask what `check` still checks: six things ([above](#the-types)). Jesse Duffield would want the bottom line to name what it acts on. Bret Victor would put the second line under a mention. Jef Raskin would refuse a press on "Todos" that means the thing the first time and the list the second, as in the trial: it goes to the list each time it is open.

## Where this differs from the trial

- Todos pressed in Home while its list is open in another window: the list gets the focus, each time. The trial goes to the todo first and to the list at the second press.
- In a window that was made wide by a drag, a mention may go below and not beside.
- `‹` in a window that Home opened goes to Home, not to a closed window.
- A drag turns no window. ↓ in a window that was taken out does not open the old thing in the list. A mention does not change what a list points at.
- "Fill", and a list pulled down above its thing, hold for all things of that kind.
- Opening never makes more than seven windows wait.

## The order of the work

1. This note.
2. `tiles` with its laws, the derive, `tileshost` and `tiles.ts` (built), and the example, in one pull request. The example is the trial with its content, one application of it in a crate of its own, and a second page with that application alone. The journey of the brief is a test in the browser at 412 and 1440 px, and the measurement of the row `dragsmooth` is taken before and after.
3. Home, the mention and the line at the bottom in `components`, with gallery cases. All three are built. The catalogue is near its limit of 120,000 bytes, so step 2, which deletes public items, comes first.
