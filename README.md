# Prosopon

A page framework. A program is a model, a pure `update` and a `view`; a small host paints the view and runs the effects the program asks for. Written in Rust, painted by a small TypeScript host. Design: [docs/DESIGN.md](docs/DESIGN.md); state that lives over time, clocks and the scene: [docs/design-circuits.md](docs/design-circuits.md); a part on a thread of its own, a design that is built in part: [docs/threads.md](docs/threads.md); how a page looks, and the three looks drawn for it: [docs/look.md](docs/look.md).

Every public item of the library crates is in the catalogue: one line each for the crates a page is written with, by name for the others. It is computed from the sources: `cargo run -p catalogue` prints it, `cargo run -p catalogue -- <crate>` prints one crate whole, and `nix build .#catalogue` gives it as a file. CI fails when the sources break a rule of the generator.

## Try it

With [Nix](https://nixos.org/download/) and git:

```
git clone https://github.com/fulfilium/prosopon && cd prosopon
nix run .#prosopon-counter
```

If Nix answers that an experimental feature is disabled, add `--extra-experimental-features 'nix-command flakes'` after `nix`. Nix may ask whether to use this repository's cache: with it, the finished page is downloaded when the cache holds this revision. Without it, the first run downloads the toolchain and compiles. Then it prints `http://127.0.0.1:8788/`. Open it: a number and a button that adds one.

The whole program is [crates/prosopon-counter/src/lib.rs](crates/prosopon-counter/src/lib.rs). Change the button's words there, stop the server (Ctrl-C) and run the second command again. The first build on your machine compiles the dependencies, also when the page you started with was downloaded. Later builds do not.

## A page of your own

An application lives in a repository of its own and takes this one by revision. Here is the counter as one. From the directory that holds the clone above:

```
mkdir -p counter/src counter/page && cd counter
cp ../prosopon/crates/prosopon-counter/src/lib.rs src/
cp ../prosopon/web/src/counter/* ../prosopon/web/counter/* page/
```

`flake.nix`, which says what is built:

```nix
{
  inputs = {
    prosopon.url = "github:fulfilium/prosopon/REV";
    nixpkgs.follows = "prosopon/nixpkgs";
  };

  outputs = { prosopon, nixpkgs, ... }:
    let
      system = "x86_64-linux"; # "aarch64-darwin" on a Mac with Apple silicon, "aarch64-linux" on an ARM Linux
      lib = prosopon.lib.${system};
      wasm = lib.wasmOf { crate = "counter"; src = ./.; };
      page = lib.pageOf { name = "counter"; src = ./page; inherit wasm; };
    in
    {
      apps.${system} = {
        default = lib.appOf page;
        check = lib.check;
      };
    };
}
```

`Cargo.toml`, which says what it is built from:

```toml
[package]
name = "counter"
version = "0.1.0"
edition = "2024"

[lib]
crate-type = ["cdylib", "rlib"]

[dependencies]
components = { git = "https://github.com/fulfilium/prosopon", rev = "REV" }
viewtree = { git = "https://github.com/fulfilium/prosopon", rev = "REV", features = ["host"] }

[target.'cfg(target_arch = "wasm32")'.dependencies]
wasm-bindgen = "=0.2.127"

[profile.wasm-release]
inherits = "release"
opt-level = "z"
lto = true
panic = "abort"
```

Put the revision of the clone where both files say `REV`, write `Cargo.lock`, and serve the page:

```
sed -i.bak "s/REV/$(git -C ../prosopon rev-parse HEAD)/" flake.nix Cargo.toml
nix run --inputs-from . nixpkgs#cargo -- generate-lockfile
nix run
```

In a git repository Nix sees only the files git tracks, so `git add` a new file before you build. What more a page needs:

- **A worker or an audio worklet** (a second script, for another thread): put `worker.ts` or `worklet.ts` beside `main.ts`, and `pageOf` bundles each as `worker.js` or `worklet.js`. A script in plain JavaScript is served as it is. The wasm a worklet instantiates has no loader, so `lib.bareWasmOf { crate, src }` builds a crate to `web/<crate>.wasm` with no loader beside it; hand it to `pageOf` as `assets = "${it}/web"`.
- **A Linux program of the same workspace:** `lib.programOf { crate, src }`, with `name` where the binary's name is not the crate's, `buildInputs` for the system libraries it links and `libraries` for those it opens when it runs.
- **One check, here and on CI:** `nix run .#check` (above) reads the `part` matrix of your `.github/workflows/ci.yml`, a `name` and a `run` for each part, and runs every part, or those you name. Each part runs in your flake's `devShells.default`, so give it one with the tools your parts call, and the directory must be a git repository. No `scripts/check.sh` is needed.
- **The Prodrome:** one revision, this repository's. Rename its two re-exports, and do not name `prodrome-core` or `prodrome-json` yourself:

  ```toml
  prodrome = { package = "prosopon-prodrome", git = "https://github.com/fulfilium/prosopon", rev = "REV" }
  prodrome_json = { package = "prosopon-prodrome-json", git = "https://github.com/fulfilium/prosopon", rev = "REV" }
  ```

## A program

For a page that keeps something, read [the board](crates/prosopon-board/src/lib.rs) first (`nix run .#prosopon-board`): an event of its own, signed by a key, held in memory, read under one root, and joined with a second copy of itself.

A program implements `viewtree::Program`. Its associated types are:

- `Model`: the state.
- `Msg`: what happens (`Clone`). A button in the view carries the `Msg` it sends.
- `Effect`: what the program asks of the host, as data.
- `Flags`: what the host gives `init` when it starts the program.
- `Slot`: the name of a source the program listens to (`Ord + Clone`).
- `Sub`: a listener, as data (`Clone + PartialEq`). Equal listeners are one listener.

Its functions are:

- `init(flags) -> (Model, Vec<Effect>)`
- `update(&mut Model, Msg) -> Vec<Effect>`: the one place the model changes.
- `view(&Model) -> Node<Msg>`: a function of the model alone.
- `subscriptions(&Model) -> Subs<Slot, Sub>`: what the program listens to. It listens to nothing unless you write it.

A program has no cause, and no `owes` or `settles`. The runtime works out which readings answer the person from the state each reading was read at, and the program answers every message at once. When the news would move the rows in view, only the picture waits, behind a line that says what is new ([docs/cause-derived.md](docs/cause-derived.md)).

[The counter](crates/prosopon-counter/src/lib.rs) is the smallest one. To go on a page a program also says, as `viewtree::host::Hosted`, how its effects and answers cross to the host; one that asks its host nothing says only `impl Silent`. [web/src/counter/main.ts](web/src/counter/main.ts) mounts it.

`viewtree::Runtime<P>` steps a program. `prosopon-slides` and `prosopon-viewer` are programs of this kind.

Write a `Program`, and write a `viewtree::page::Page` only for a page that writes parts kept in a Prodrome store and has the runtime send each write and show where it stands, as the recipe box does: that second form is an experiment and may change ([docs/one-circuit.md](docs/one-circuit.md)). `Writes` says where those parts are kept, and `prosopon-example` and `prosopon-recipes` are written this way. A program whose shared parts exist in some of its cases only, such as a talk that begins after two people met, holds a `viewtree::live::Live` in those cases ([docs/shared-parts-inside.md](docs/shared-parts-inside.md)). What such a page keeps for itself, such as the person's seat in the talk, stands beside the store in one `prosopon_store::Alongside`, and the device keeps both in one write.

## Crates

- `crates/viewtree`: the view tree, the keyed diff, the patch format and the runtime
- `crates/partnames`: `viewtree` for the crates that draw the library's parts; it puts the library's name before each class, so no rule of a page reaches a part by a plain word
- `crates/tiles`: one desktop of windows, each a place in one application, drawn as a function of a rectangle ([what a window and a desktop are](docs/windows.md))
- `crates/tiles-derive`: `#[derive(Applications)]`, which `crates/tileshost` exports: an enum with one application's pages in each case, as the pages of one desktop ([how to write it](crates/tiles/README.md#applications-of-different-crates))
- `crates/prosopon`: the effects a page asks of its host and the inputs the host answers with
- `crates/prosopon-counter`, `web/src/counter`: the counter, the smallest page
- `crates/prosopon-balancingpole`, `web/src/balancingpole`: a pole that keeps itself up on a cart: a toy with four clocks, readings that come late and an exact replay ([what it means](docs/balancingpole.md); the state that late readings correct is `clocked::log`: [what comes in late](docs/late-values.md))
- `crates/prosopon-board`, `web/src/board`: one board held twice, a signed event of its own joined by the Prodrome's exchange
- `crates/simulator`: whole systems in a plain test: programs on their devices, a server, the network and time, played from a schedule, with the laws that a test asks of any schedule
- `crates/prosopon-talk`, `web/src/talk`: a talk of two on a signed shelf: a long one, the page that `web/e2e/talk-measure.ts` times, and `?who=Ada` or `?who=Bo`, one that the two write from their own devices
- `crates/prosopon-prodrome`, `crates/prosopon-prodrome-json`: the Prodrome this revision is built with, re-exported for an application to depend on
- `crates/wire`: writes the TypeScript of the contract (`scripts/wire.sh`)
- `crates/prosopon-example`, `web/src/example`: a counter, a feed a clock adds to, a keyed list and a block, and tasks kept in a store; `?page=about` is a page that only reads, `?page=lines` a list whose place is in the address, `?page=dial` a picture the program draws on a canvas, `?page=films` two films that a person stops, moves through and finds as they left them, `?page=talk` a message that is kept on the device and posted in one step, `?page=answers` a talk whose messages hold steps, a table, a picture, a question and an answer that is being written, `?page=desk` requests for money that a phone answers: the device signs and keeps each answer, and a desk judges it, and `?page=tally` two programs in one tab over one store that a worker holds
- `crates/prosopon-slides`, `web/src/slides`, `web/slides/deck.typ`: a slide deck you present from, each slide a page of
  a Typst document
- `crates/prosopon-store`: a Prodrome store read in a page: the address that names stores, the fetches of their objects and the
  open todos the library reads from them. It has no page and no module of its own, so an application that lists or prices a
  store takes it and not the viewer
- `crates/sourcefield`, `crates/prosopon-source`, `web/src/source`: a field of Typst source with highlighting, completions, hover text and a preview of the last page that compiled; the circuit is `sourcefield`, the page is the demo
- `crates/tileshost`, `crates/prosopon-tiles`, `web/src/prosopon/tiles.ts`, `web/src/prosopon/desktop.ts`, `web/src/tiles`: the browser host of `tiles` (the drawing of a desktop, what a press or a touch does, what of `components`' line at the bottom and of Home there is, in `tiles.ts` the DOM that equals it, with Home, Escape and the history's entries, and in `desktop.ts` the rest of a page over a desk, [how to write one](crates/tiles/README.md#a-desktop-in-a-browser)), and six small applications on one desktop, whose pages link to each other, with the todos also alone on a page of their own
- `crates/prosopon-viewer`, `web/src/viewer`, `web/viewer/list.typ`: the open todos of one or several stores in the order of
  their price under their groups, read from the address's stores with the Prodrome library and typeset from the rows ([plan](docs/viewer-plan.md))
- `crates/clocked`, `crates/scene`: circuits written in Rust, on clocks, and what a frame draws ([docs/design-circuits.md](docs/design-circuits.md), and [docs/circuit-language.md](docs/circuit-language.md) for the language of `circuits`); a page with sound, a game or a moving drawing starts at [how a page and a sound meet](docs/design-circuits.md#14-how-a-page-and-a-sound-meet), and an audio looper built on them is in [fulfilium/flooper](https://github.com/fulfilium/flooper)
- `crates/circuits`: a language for circuits, inside Rust, which knows wiring and takes the operations from a set that a use brings, such as `circuits::numbers`: a circuit written with values that stand for signals is data, which holds definitions and calls them, and which can be run, compiled to a WebAssembly module, written out as equations and started again, and which says the delay from each input, the work of a tick and what a change left the same; no page uses it yet ([docs/circuit-language.md](docs/circuit-language.md))
- `crates/clocked-derive`: `#[derive(Part, Views)]`, a struct of parts as one part routed by field, an enum of parts as their sum, and a struct whose parts hear each other on every tick; each describes its wiring (`Circuit::wiring`)
- `crates/components`: parts of a page that name no application: a choice of a few, a toggle or switch, a checkbox, a share that settles, a row with its number as a bar, a share over time as a line that steps, a text drawn as a code that a camera reads, and `components::stack`, a stack of named layers the page drives
- `crates/prosopon-gallery`, `web/src/gallery`: every piece of `components` in every state on one page, and at `?sheets` a page to write on that opens each of its sheets
- `crates/prosopon-hosts`, `web/src/hosts`: the page of the browser hosts: a sheet, a layer with Back, a settled mark, a toast with Undo, and the stay law
- `crates/prosopon-recipes`, `web/src/recipes`: a recipe box the device keeps, the same in every tab, written from the catalogue alone to find what the library lacks ([the list](crates/prosopon-recipes/README.md))
- `web/src/prosopon`: the painter, the host, `typeset.ts`, which compiles a Typst document in the page, `device.ts`, which keeps on the device the things that a program names, removes what no root of the program names any more, and signs for the program with a key that no script can read, `line.ts`, which serves a holder of a page's store that takes things (the device, or a person behind a relay), `canvas.ts`, which draws a `scene` as a part of a page, and the hosts `layers.ts`, `settled.ts`, `toast.ts` and `focus.ts`, `stay.ts`, which drops a press on a control, or on what stands where no control is, that came less than 500 ms ago or moved up or down in the window then, on the page or in a layer, but never one of the keyboard, and never one before a look has seen a control in the document, so the first drawing takes a press at once, `floor.ts`, which places what stands at the foot of a page by its `data-foot` layer, above the phone's keyboard, and measures what stays at its top (`data-head`), so that a control reached with Tab stands between the two, and which gives the page room at its top for what comes over it there, so that no line moves, and `scroll.ts`, which keeps in place what the reader reads, and keeps the end of a talk in view, also while its last message grows

## Run an application

```
nix run .#prosopon-counter
nix run .#prosopon-board
nix run .#prosopon-example
nix run .#prosopon-slides
nix run .#prosopon-viewer
nix run .#prosopon-source
nix run .#prosopon-hosts
nix run .#prosopon-gallery
nix run .#prosopon-recipes
nix run .#prosopon-talk
```

Each builds the application and serves it on http://127.0.0.1:8788/ (an argument names another port, or a `host:port` to listen on another address; it never listens on every interface unless you say so). The slides open
on a deck that presents Prosopon, typeset in the browser from `web/slides/deck.typ`: right, space or page down for the
next slide, left or page up for the one before, `p` for the presenter's view, `?` for all that can be done, a tap on the right or left half of a
phone. The address (`#7`) holds the slide. The viewer takes a store's address in the page's: `#/?gh:owner/repo@ref/dir`, or
`#/?https://host/path/` for a static host whose `objects/` and `index.json` lie under it, and lists the store's open todos.
A base URL is https; plain `http://` is read only on this machine (`localhost`, `127.0.0.1`, `[::1]`) or at the origin the page was served from over plain http, so a page served over https reads no plain http store.
Several stores in one list are joined by `&`: `#/?gh:a/b&mine=https://host/path/`, each optionally labelled with `label=`.
A part that starts with `+` is not a store but the objective, `+<genesis>/<id>`: a group of any listed store, under which every listed todo is priced, so
`#/?a=gh:o/a&b=gh:o/b&+<genesis of a>/launch` prices the todos of `a` and of `b` as one plan. Without it each store is priced under its own root.
An address that names no store (`#/`, `#/todo/<id>`, or none) lists the store beside the page: the one under the directory the page is served from.

A phone can be the deck's remote. Start the deck on a private network address, `nix run .#prosopon-slides -- <host>:8788`,
open `http://<host>:8788/#prosopon/1` on the computer that shows it and `http://<host>:8788/?view=remote#prosopon/1` on the
phone. Pages with the same name in the address (`prosopon`) share one place, which the server holds in memory: a press or a
tap on either writes it, and both move when the server sends it. The remote shows a big Back and Next, the slide's notes and
"n of N". The server asks nobody who they are, so name an address only a network you trust can reach.

## Test

```
scripts/check.sh                                              # everything CI's `check` runs, part by part
scripts/check.sh clippy "rust tests"                          # some parts, by their names in .github/workflows/ci.yml
nix develop --command scripts/web-test.sh web/e2e/example.test.ts   # one TypeScript file, over generated types (scripts/wire.sh)
```

## Licence

MIT OR Apache-2.0, at your option: [LICENSE-MIT](LICENSE-MIT), [LICENSE-APACHE](LICENSE-APACHE).
