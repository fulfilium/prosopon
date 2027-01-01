# Prosopon: what it holds and where its edges are

A page is three things: a model, a pure `update` that answers the effects to perform, and a
`view` that is a function of the model alone. Everything a page wants done is data (an
`Effect`); everything the world tells it is data (an `Input`). A small host paints the view and
performs the effects. Prosopon is the part that names no application.

This document comes from the first application at a161afd8, where the framework was written.
It says what the repository holds, how its pieces depend on each other, and what an application
supplies.

## What the repository holds

- **`viewtree`**: the view vocabulary and `kit`, the keyed diff, the patch format, `Program` and
  `Application`, the runtime, the JSON host and `export_element!` / `export_application!`, and
  `View`, the view of a part on the event clock. It depends on `clocked`, and on `serde`,
  `serde_json`, `ts-rs` and the Prodrome's JSON crate, all behind the `host` feature.
- **`tiles`**: one desk of panes, each with the pages a person came through, changed by acts and arranged for a viewport. It depends on
  nothing else here.
- **`prosopon`**: the vocabulary between a page and its host: `Effect`, `Input`, `Reply`, `Sub`
  and `Slot`, each generic over what an application adds (its context, its own effects, the
  readings and keys its host keeps), the pure parts of reading an answer, and what a device keeps for a page
  (`Device`, `Thing`, `Root`, `Keeping`).
- **`circuits`**: the language of [circuit-language.md](circuit-language.md): signals in Rust that write a circuit as a table of
  equations and calls over a set of operations, of which `circuits::numbers` is one, and the readings of that table: its run,
  its text, its delays, its work and its classes. It depends on `clocked` alone, and only the tests of `prosopon-balancingpole`
  depend on it.
- **`prosopon-counter`**: a counter, the smallest page and the README's first command.
- **`prosopon-balancingpole`**: a toy pole on a cart, whose four parts run on clocks that drift apart. It depends on
  `clocked` and `scene` for the toy, and on `viewtree` and `components` for its page ([balancingpole.md](balancingpole.md)).
  Its tests write the pole and a Prodrome term that judges it as one circuit, with `circuits` and the Prodrome.
- **`prosopon-example`**: a counter, a feed a clock adds to, a keyed list with a field per row, a Typst block, and tasks kept in a store,
  and beside it a page that only reads (`about`) and a list that keeps its place in the address (`lines`).
  It depends on `viewtree`, `prosopon` and the Prodrome's JSON crate alone. Its scene test
  drives it through the JSON host and checks that a reorder makes and removes no node and each
  row keeps its field and words.
- **`web/src/prosopon/`**: the DOM painter, patch delivery, the mailbox, scrolling, files, the run
  loop, the host with its drain and subscriptions, the timing measure, and the handlers of the
  effects that need nothing of an application (`effects.ts`: `Get`, `Post`, `Timer`, `Focus`,
  `Scroll`, `Copy`, `Toast`, `Mark`). Sources are listened to in `sources.ts`: `At`
  (through a clock port), `Frames` and `Stream`, and for a page that writes, its store and
  the notice of its newest undoable write (`sources.page`). `device.ts` keeps roots on the device, and
  the things they rest on: what no root names is removed. The effect `Keep` adds roots and takes away those they
  replace, in one write; `Forget` empties the set; and the source `Device` tells what this tab or another added and
  what is gone. Each root says whose its things are, the person's or from outside; the device stores that, `Changed`
  carries it, and what is kept as the person's is named to `writes`. `typeset.ts` is a door for blocks that
  are pages of one Typst document (below).
- **`prosopon-slides`**: a slide deck to present from: the deck's pages and their notes, the
  place in it, next and back as steps, a presenter's view, the keys, and the place in the address.
  It depends on the same three crates as the example.
- **`prosopon-store`**: a Prodrome store read in a page, with no page of its own: the address that names the stores
  (`address`), the fetches of their objects with their bounds (`fetch`, `bounds`, `names`), and the rows of the open
  todos and the page of each todo that the library reads from what was fetched (`list`, `Listing::read`), with each
  event's note as words and links (`note`). For a page
  that writes, it has the tab's half and the store of record's half (`shelf`, `office`), and the shared part that keeps
  records by name (`records`). It depends on
  `viewtree`, `prosopon` and the Prodrome's crates.
- **`prosopon-viewer`**: a store's open todos in the order of their price under its groups. The
  address names the store, the host fetches its objects (`Get`), the program reads them with
  `prosopon-store` and hands the rows to the host's typesetter as the body of a `Post`
  (`docs/viewer-plan.md`). It holds the program, its view and the export of its browser module.
- **`web/src/example/`**, **`web/src/slides/`**, **`web/src/viewer/`** and **`web/run.sh`**: each application's page, and
  the one script that builds and serves any of them by name. `web/src/prosopon/plain.ts` fills what a
  page that is always on screen would otherwise repeat. It takes parts of the program's own as the
  host does, and `web/src/prosopon/canvas.ts` makes such a part from a `scene`.

## The page stays still, and whose reading it is

The model is the fold of every message, and each message's effects and listeners reach the host at
once, whether or not somebody reads. The page is the view of the model now. While that view would move a row in the
window, the lists in it are those of the view of the last model whose rows it was allowed to show (`Runtime::seen`).
So what waits is lists: a line at the foot, a heading or a button outside a list is of the model now in any case, and an
application writes nothing for that. A heading that counts the rows may then count one that waits; the line with "Show"
says how many do. Where the view now has no such list, as when it says "Nothing here" in the place of one with rows in
view, the part of the page that held the list waits whole.
The window begins at the first thing in view, also a heading: that is what the browser keeps in its place, and only while the
page is scrolled. So a row that comes over the rows in view shows at once when they are first in view, and waits when the page
stands at its start.

A reader who has the last message of a talk in view holds another place: the end. A row after the last one seen is taken
as in each list, and `scroll.ts` keeps the end where it stands on the glass, so the row comes into view and is not news. Whose the
row is changes nothing in this. A person who sends a message goes to the end, and rows that waited for a press on "Show" are shown
with it.
A row that is still being written says so (`aria-busy`, which `talk` sets for `Bubble::Growing`). While it is the last row
in view, a reading may add to it, and may end it: that moves no other row in view, and its reader waits for the rest. With other
rows in view under it, it waits as each row does.
A row is an item of a list and nothing else: the parts of a `row`, a `column` or an `item`, and the groups of a grouped list, have names for the
diff and are not rows, so a message under the last row in view shows at once above the box to write in.
A list is one lazy part and each of its rows is a lazy part in it (`Rows` in `viewtree::optic`), so a letter typed
beside a list of 1,000 rows draws none of them, and one more message draws one. A row is a function of its key, its
focus, its mark and the list's `with`, and the compiler refuses one that reads anything else.

A reading also adds rows above or below what is in view, where they move nothing and nobody sees them. The line on
the page tells the reader of both kinds (`Runtime::news`): "2 new" counts the rows that readings brought and that
have not been in view since, whether the page draws them or waits with them. A row that the person's own step, on this
page or another device of theirs, an answer to them or a source's first message brought is not news. Where nothing is new and the page waits, the line
says "2 updates": how many rows would change. A row that only changes out of view is not told, since a counter
there would hold the line for ever. "Show" draws the model now and puts the first new row in view. A row that the
header, or what stands at the foot, covers whole is not in view. A row that comes into view is no longer new, and
neither is one that "Show" went to, so each press goes on to the next.

A picture that waits is also let in by a state that holds or refuses a write of the person's, since it is read
whole. A source's first message goes to both models, so it shows at once and lets in nothing of another source: a
source may speak first long after the page opened, as one that reports a scroll does.

A move of the address is not a reading. The person followed a link, went back or typed, or the program
answered a step of theirs with `Go`, so the move is the person's (`Input::Moved`, which a page hears with
`address: sources.address`) and goes to both models, as a press does. The page shows the place at once and
what waits still waits, unless the new place holds none of the rows in view: then the page is the view of the
model now, nothing waits, and what had waited is drawn when the person comes back. The browser scrolls once
the place is drawn. A link is a new visit, so its place stands at its top, also when the person has been there
before. The way back of `components::page` is a return: it goes to the nearest visit of its place in the history,
before this one or else after it, which stands where they left it, and adds no step. If the person has not been
there since the page loaded, as when the page was opened at a place inside it, the way back is a new visit too.
A program asks for `Go` only in answer to a step of the person's: asked for by a timer, it would move the page
under them. What the person's device says of the page, such as the size of the viewport, is an `Input::Context`. It is no news from
anybody else, so a context is the person's, as a move is: the page shows it at once, what waits still waits, and what it asks for is
asked by them.

A handler belongs to the page. While a list waits, a press on one of its rows is said of the older model,
and a press outside the lists of the model now. Both models take either message, so the older one may
hear a message that its own view did not offer: the model now decides what it means and asks its effects,
and the rows the person sees answer from the older one. When the model has lost the row, `update` finds
no such key, as when a press crosses a reading on its way. The answer to an ask that a press made goes to
both models in the same way, so it shows at once and what waits for another reason still waits. But an ask can be made from a reading that waits, as one that names the
revision it read is, and the older model then drops the answer. So when an answer to an ask that a press
made changes the rows of the model now, and leaves those of the older one as they were or does only a
part to them, the page shows the model now, with all that waited. An answer that leaves the rows of the
model now as they were lets in nothing: a refusal in words, which stands outside the lists and shows at
once, or an answer that is the same as what waits already. A reading that answers a write the model sealed
is different, because what else it brings is nobody's answer: only the model takes it, the rows that it
rewrote are drawn at once as the model now has them, where they stand, and the rows that it brings wait as
those of any reading do. A rewritten row stays as that message left it until a step of the person's changes it,
so what a later reading does to it waits too. A row that the same message changes for another reason shows at
once with them, because `Program::sealed` names writes and not the rows that they stand on: so a row that
reads differently below a new one, as a talk's message does where its time stands over the one before, changes
while the new row waits. A message that says what a row becomes means the same to both models. One that says "the
other way round" does not, once the model has turned the row, so write the first kind.
A message that refuses such a write (`Sealed::refused`) takes the person's step back: what it corrects is what they
did, and where it is said may be a row that they do not have, so both models take it and it is shown at once, with all
that it brings.
`Effect::Focus` and `Effect::Scroll` act on the page as it stands, which may hold older lists.

A write of the person's is known by the object it became, named in lowercase hex.
The tab keeps those names (`web/src/prosopon/writes.ts`) and tells every page that is open each of them
(`Host::wrote`), since a write made on one page changes what the others read. In each page the
write is pending until the host hears a reading that ends it, from each source on its own. A
reading says the state it was read at (the `at` of `Input::Held`, `Input::Heard` and
`Reply::Held`), and the host, not the program, works out which pending writes that state includes
and ends: by default from the objects `at` lists, or, for a host that keeps a Prodrome replica, by
`prosopon_store::covers` installed with `Host::cover_with`. The heads of a store do not name a
write another write stands on, so a host without a replica asks its box about its writes by name.
A program has no `covered` to write. A reading that includes or refuses a pending write, or
answers an ask the person's frame made, is the person's and shows at once, whether the write is
named before the reading or after it (`Host::wrote` then shows the model now). An ask that is made again
before its first answer, of the same kind, stays the person's.
Opening the page is a step of the person's too, so the asks it makes are theirs, and so are those that an answer of
theirs leads to, however many follow: a page that loads by one-time asks says nothing for that. The ask of a clock
(`Answerer::Clock`, an `Effect::Timer`) is the exception. It is the person's when a press, a letter, a move of the
address or a context made it, as when a page waits a moment before it searches. One that the opening or an answer made is nobody's,
and neither is what its tick asks for: a page that asks again each minute would otherwise show each change of
somebody else's as the person's. So a program does not start such a clock from a context, also not from the one that the
host tells it as the page loads. A source that says it has read
nothing yet has not loaded. A page that seals its own writes (`page::Paged`) needs no host for
this, and neither does a program that holds a `live::Live`: its model knows which of them the store has not answered (`Program::sealed`), and a
message that answers one, taken or refused, is the person's. A source that only the person writes
to, on this page or another tab, says so in place of a state (`ReadAt::Own`). A source that others write to as well
says with each reading who made what changed since its last message (the `whose` of `Input::Held` and
`Reply::Held`): `Person` when the person alone did, as on another device of theirs, and `Outside` when anybody
else did or the host cannot tell. What the person made goes to both models, so it shows at once and lets in nothing
of another source; a row of somebody else's that waited in the same list then shows too, and is still counted as
new until it is in view. What others wrote and told in
a source that never loads says `ReadAt::News`: it is a reading even as the source's first word, as when
a page keeps what it was sent and hears of it from the device. Any other reading, including another
device's fold that lacks the person's write, leaves the page as it was when it would move the window.
A program has
no cause code to write. The laws are in `docs/cause-derived.md`.

## Dependencies point one way

```
prosopon-example, prosopon-slides, prosopon-viewer -> prosopon -> viewtree -> Prodrome JSON crate
                                                   \-----------> viewtree -> clocked
prosopon-viewer -> prosopon-store -> prosopon
prosopon-viewer -> components
circuits -> clocked
clocked-derive (a proc macro; its expansion names clocked and viewtree)
tileshost -> tiles
tiles-derive (a proc macro, which tileshost exports; its expansion names tiles and tileshost)
```

The Prodrome is taken by git revision, one sha, so the framework and an application read the
same specification. The repository depends on no application crate, and no application crate
is named in it. `web/test/framework.test.ts` holds the TypeScript to the same rule: files under
`web/src/prosopon/` and each application's directory import only each other and the generated files.

## The contract is declared once, in Rust

The files of `web/src/wire/generated/` (`viewtree.ts`, `prosopon.ts` and others) are written from the crates' `contract::typescript`
by `crates/wire` (`scripts/wire.sh`) and are not committed. `prosopon.ts` carries `Effect`, `Input`, `Sub`,
`Reply`, `Behind` and `Nothing` with the application's types as parameters, so an application
instantiates them in a few lines. `slides.ts` holds the types of the deck's own effect. `Slot` is not in
`prosopon.ts`: it never crosses, since the host names a slot by its handle.

## What an application supplies

The framework passes the host a table of ports: how to read, how to post, how to show a toast, and
how long an offer stays. The application also supplies the handlers of the effects that name
its own registers, address or tiles (`Again`, `Rendered`, `Go`, `Replace`, `Leave`, `Back`,
`Press`), and the listeners for sources that read its own state (`Hold`, `Watch`).
An effect of the application's own (the `X` of `Effect`) has an ask `Waits<A, T>`, and the page's script performs it with a
function that answers with a `T`; `plain.mount<S, V, C, X>` takes one function for each case of `X` as `own`, and a missing one,
one too many or one that answers with another type does not compile. The page has to name `X`: where it leaves the types out,
nothing ties it to its program, and an effect without a function throws when the program first asks for it. A refusal that
the program expects is a case of its `T`. A function that throws, or answers with what JSON cannot hold, is a fault: the
console tells it, and the program hears `Unreached`. A stream of the application's own
comes from a `Waits<W, T>`, and `sources.says` gives the script the function that says a `T` and whose
it is: `Person` for what the person drove, which the page shows at once.
A framework wrapper over those would only call a port, so they stay out.

An application fixes the generic parameters once, in aliases; the example's are in
`crates/prosopon-example/src/lib.rs`.

## An application outside this repository

An application in another repository takes this one as a flake input and by git revision in its `Cargo.toml`, the same sha
in both; [the README](../README.md#a-page-of-your-own) builds one from nothing. For what `prosopon-prodrome` and `prosopon-prodrome-json` hold, that sha is the only one it names: a type
of the Prodrome must be the same type in the application and in the framework, and the Prodrome's derives write its crates'
names, so `prosopon-prodrome` and `prosopon-prodrome-json` re-export them and the application renames them to `prodrome` and
`prodrome_json`. The flake exports what builds and checks it, as `prosopon.lib.${system}`:

- `wasmOf { crate, module, name, src, level }` builds the application's crate to a browser module, as the applications here are
  built (`wasm-bindgen`, `wasm-opt`, a brotli file). `src` is the application's source tree, with its `Cargo.toml` and
  `Cargo.lock`. Two settings trade size for speed, and both are the application's: the `wasm-release` profile in that
  `Cargo.toml` (this repository's asks for `opt-level = "z"`), and `level`, what `wasm-opt` is given after `-O` (`z`
  unless it says another). One application outside measured a press at 111 ms, and at 61 ms with `opt-level = 3` in its
  profile.
- `bareWasmOf { crate, src, module, level }` compiles it the same way and runs no `wasm-bindgen`: `web/<module>.wasm` with no loader,
  for a thread with no loader, such as an audio worklet. The crate exports its functions itself.
- `pageOf { name, src, wasm, module, assets }` bundles the application's page. `src` holds `main.ts`, any other TypeScript,
  the module's `<module>.d.ts` and the files the page serves as they are. A `worker.ts` or `worklet.ts` there is bundled as a
  script of its own. The framework's TypeScript and the contract's generated types are put beside them and checked and
  bundled with them, and `components.css` and `serve.mjs` are served beside the page. TypeScript's DOM library does not
  declare what an audio worklet's global scope holds, so a `worklet.ts` declares what it uses. An application with effects
  of its own writes their types as this repository does (`ts-rs`, `viewtree::contract::module`, as in
  `crates/prosopon-slides/src/contract.rs`) and gives a `src` that holds that file too.
- `appOf page` is the app that serves a built page on `127.0.0.1:8788`, or where its argument says.
- `programOf { crate, src, name, buildInputs, libraries }` builds a program of the same workspace for this system, and wraps
  it to find the libraries it opens by name.
- What `wasmOf`, `bareWasmOf` and `programOf` build has `cargoArtifacts`, its compiled dependencies, in two layers: what the
  lock file takes from registries, and over it what it takes from git. A new revision of this repository makes only the
  second again, unless a manifest changed ([build-once.md](build-once.md)). An application's CI keeps both when it keeps
  `cargoArtifacts`. A build over the layers gives its sources a new time first, so that cargo compiles the workspace's own
  crates and takes none of the empty ones that a layer compiled.
- `check` is an app: `nix run .#check` runs, on this machine, the parts of the `part` job matrix of the repository it is run
  in, each in that repository's development shell. It is what `scripts/check.sh` here calls.

The framework keeps its own nixpkgs, crane and flake-utils, so the application's inputs `follows` them and builds with the
toolchain the framework is tested with.

## The example and its one command

`nix run .#prosopon-example` builds the example's program to wasm, bundles its page with the
painter and serves both on `127.0.0.1:8788`. It reads no deployment. The page gives the host its
own ports: the answer to the block's ask (the count and its square as plain words, since no Typst
compiler runs in the page), a notice, and handlers for the effects the framework leaves to an
application. The scene `web/e2e/example.test.ts` opens the served page, counts, adds two rows,
types, reorders, and checks each row kept its words.

## Browser scenes for an application outside this repository

The harness of this repository's browser scenes is in `web/harness/`, which holds nothing about this repository: `cdp.ts`
drives Chromium over the DevTools Protocol with no dependency, `harness.ts` gives a file one headless browser, a
phone-sized page and `scene`, which keeps a screenshot of the page when it fails, and `node.d.ts` declares the part of
node they call. An application in another repository takes that directory from its framework input
(`${prosopon}/web/harness/`) and bundles its scenes with `esbuild` as `scripts/web-test.sh` does. It serves its own built
page, which holds `serve.mjs` beside it, with `serveSite(site)`. Another server of its own, a second process a scene talks
to, it starts with `served(command, args)`, which answers the address the command prints and a `stop` that answers once the
process is gone; a scene that stops it and starts it again on the same port has a server that went away and came back. A scene that needs
more of the browser, a fake microphone say, gives `suite` the flags of Chromium that say so. The time zone and the
language of dates need no flag, since `TZ` and `LANGUAGE` set them.

## A Typst document in the page

`typeset.of(assets)` (`web/src/prosopon/typeset.ts`) compiles one Typst source in the tab with
the `typeset` crate's WebAssembly module (`crates/typeset`), which the application serves beside the
page with the fonts the source names, and with the files it imports (`files`, such as the look's
colours in `look.typ`). The module is Typst's compiler for paged documents and its
SVG export and nothing else: no PDF, HTML, bibliography or package code is reached. Each page
comes out as an SVG of outlines, with the page's words as invisible text over it, so a search of
the page finds them and `textContent` reads them. It gives the host two things:

- a door (`painter.Door`): a block keyed by a page's number, from 1, shows that page as an SVG
  whose view box is the page's size, so it fills its pane at the page's aspect ratio;
- `read(label)`, the answer to a document-level ask: the count of pages and the value of each
  `metadata` labelled `label`, in the document's order. `read(label, data)` compiles the document
  again with `data` as the JSON file `/data.json`, which the source reads with `json("/data.json")`:
  a program's rows reach the document as values, and no text in them is read as markup. The blocks
  then draw the pages of that compile.

The source is compiled once, on the first ask with no data, and every block and ask is answered
from the last compile; a page that never asks never loads the compiler. A document the compiler
refuses has one page, which shows the compiler's words (`deck.typ:5:13: error: ...`): Typst
compiles a document whole, so an error leaves no other page to show.

## The slides

`nix run .#prosopon-slides` serves a deck of eight slides that presents Prosopon. The deck is
`web/slides/deck.typ`, one page a slide, and each slide's notes are a `metadata` labelled
`<notes>` on its page. The program opens by asking for its pages with an effect of its own,
`Own::Pages`; the page's script performs it with `typeset.read("notes")`, and the program reads that
answer once into a `Deck`: the count of pages and the notes of each. The model is the deck and the place in it (a `Place` holds its
deck's last index, so next and back are total). A slide is a block keyed by its page's number.
What can be done is said once for each view, in `Model::offers` (`components::Offers`): the keys, the buttons, the
presenter's line of keys and the sheet for `?` are read from it. The address holds the slide: the page reads `location.hash` as
the program's flags and, when the address moves, as an `Input::Moved`; the program writes it
back with `Effect::Replace`. The presenter's view is laid out by the page's CSS: `tiles` arranges
separate pages, and nothing in `web/src/prosopon/` draws one. The scene `web/e2e/slides.test.ts`
checks that a page is drawn as SVG, goes next (to the page the presenter showed as next), back and
to the presenter's view, and reloads.

## Not in the framework

A view tree is not a replica, a fold or a sync. Nothing here is generic over a store's schema; an
application that keeps data joins the two itself.

## Where the code came from

The first application's repository holds the history of these files before a161afd8. Its
split into this repository went in steps: the generic part of its runtime became `prosopon`; the
painter and host became `web/src/prosopon/`; the example and its page followed; the last step
was this repository, which the application then takes by revision, as it takes the Prodrome.
