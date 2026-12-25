# Plan: the store viewer as an application of Prosopon

The library (`fulfilium/prodrome`) has a viewer: a page that takes a store's address from the page's
own address, checks the objects with the library's core compiled to WebAssembly, and lays the store
out with Typst (`docs/viewer.md` and `docs/design-viewer-stores.md` there). This plan makes it an
application of this framework: a second application beside `prosopon-slides`, and the page where a
store's open todos are read in the order of their price under the store's groups.

The application is a crate, `crates/prosopon-viewer`, with its page in `web/src/viewer/`. The
framework does not become a dependency of the library's repository. The library's crates are this
application's dependencies, taken by git and revision as `prodrome_json` is in the root `Cargo.toml`.
That revision is `52e5590`, which has no `reading/src/groups.rs` (it arrived in the library's
pull request 200). Stage 1 moves the one revision to a commit that has it, and the slides build
against the new revision in the same pull request. I read the library at `6136d90` (main).

## 1. What it takes, and what it shows first

**It takes** a store's address in the fragment of the page's address, in the grammar of section 1 of
the library's design note: `gh:owner/repo[@ref][/dir]` or an https base URL (plain http only on loopback, or at the origin the page itself came from over plain http), with an optional label
and an optional pin of the genesis. The application parses the fragment once, into a type that
holds only an address that can be fetched (the way `crates/prosopon-slides/src/address.rs` parses
the deck's place), and keeps the old parser's four laws (print then parse is the identity, and a
`gh:` address with `.` or `..` stays inside its repository). Stage 1 takes one store; several
stores in one list are stage 4. An address that names no store means the one store at the page's own
base URL (the directory it is served from, which the page tells the program beside the fragment), so the
library's Pages site, which serves the store beside the viewer, opens with no fragment. A fragment that names
stores reads those alone; the base is parsed only where it is the store.

**It fetches** with the framework's `Get` effect, to the store's host alone and with no
credentials. It reads `index.json` beside `objects/`, and for a `gh:` address with none it asks
GitHub's tree listing, as the old viewer does. Then it fetches every object the listing names, at
most 16 at a time, with the old viewer's bounds (section 5 there).

**It checks** with the library, in the application's own module: the objects go through the check
that `prodrome-wasm-exports` runs in `join::read_address` (`Replica::sent(..).read()`): an object
whose bytes do not hash to its name is left out with everything that rests on it, and the page says
which. The page checks nothing in TypeScript.

**It shows first** the list of open todos, each with its price and the groups that name it:

- The plan: `groups::Plan::read_with(set, objective, now, moves, against)` (`reading/src/groups.rs`)
  over every entry of the listed stores, open or closed. With no objective in the address, each store is read
  alone under its own root: `Groups::root(store)` says whether the store has one root group, and
  `Plan::read_with` is called with it. With an objective (`&+<genesis>/<id>`), all the listed stores
  are one set and every todo is priced under that group. `Plan::price(at)`
  is the price of an open action under the objective, low meaning urgent. `Plan::shape(root)` is the
  tree of groups, and the groups that name a todo are the `Shape::Group` nodes whose members
  include it. A todo that the objective does not reach has the price 1.
- The order: `view::list_order_by` (`reading/src/view.rs`) with `Plan::price` as the number, so
  rows with a price come first in ascending price, ties by genesis and key, then rows with none.
- The rows are the open entries of `view::entries` (or `join::list` once stage 4 has several
  stores). The application sorts and prices nothing itself.

**Where the store has no one root** (`Root::Missing` or `Root::Several`), `Plan::price` is empty.
The page then orders the rows with `view::list_order` (each row's own value, as the old viewer
does) and says above the list why no price is shown, naming the several roots when there are
several. I checked the library's public roadmap store (`roadmap-data`, directory `roadmap`): none
of its 284 objects mentions a `Group`, so today that store lists in this fallback. The groups
reading is shown on a fixture until a root group is written into the roadmap store. That is a
change in the library's repository, outside this plan.

**A todo's page** (`#/todo/<id>`) shows the todo's text and price, its groups, and its history: the
events of its entry, in order, as `view.ts` of the old viewer reads them from the core's `entries` answer. Each event
has its note under it: `prosopon_store::note` reads a note as words and links, and a long one is cut until it is opened.
Stage 3 names the functions after reading that code; nothing is added to the library.

## 2. What it reuses, what it replaces

**Reused:** the library's core checks, but linked into the application's own wasm module through
`prodrome-wasm-exports`, whose manifest says a host depends on it by git. The old page loads a
separate prodrome module and calls it from TypeScript; the new one has one module, and the
Prosopon `update` calls the library's Rust directly. The reason is that `prodrome-wasm` exports no
plan (`grep` of `wasm/` finds no `groups`), and the library may not change here. **Typst** is
reused as the framework already carries it: `typeset.ts` with the typst.ts compiler and renderer
that `flake.nix` fetches for the slides. The viewer's Typst package (`typst/lib.typ`: the list, one
item, the pie charts) is moved into the application as its document and changed to show the price
and the groups. Until stage 4 there are two copies; stage 4's library pull request deletes the old
one, so one copy remains. The old viewer's sanitiser and its rule that no item's text runs as Typst stay: the
application passes text as data to the document, never as markup.

**Replaced:** `viewer/src/*.ts` (address, fetch, stores, main, view, the painter by string) by the
framework's painter, `Get`, `Sub` and the application's `update`; the service worker's cache of
checked objects, by the browser's own HTTP cache until stage 4 measures a need; `typst-wasm/`, the
library's own Typst build, by the framework's. The one thing the old viewer does that the new one
does not do at first is the editor on the item page; it saved nothing and is not carried over.

**The old site** (<https://fulfilium.github.io/prodrome/>) keeps serving until stage 4. In stage 4 a
pull request in the library's repository changes `pages.yml` to publish this application's build and
deletes `viewer/`, `typst-wasm/` and the viewer's Typst package in the same pull request, so the old
viewer is gone when the new one is live. The maintainers launch that pull request as part of stage 4.
The old links keep working because the route and address grammar are kept (`#/`, `#/todo/<id>`,
`#/?<store>`); `#/` and `#/todo/<id>` with no store read the site's own store.

## 3. The measures

For the roadmap store (`gh:fulfilium/prodrome@roadmap-data/roadmap`, 284 objects), the time from
opening the page with a cold cache until the list is on screen, and the bytes downloaded.

**The old viewer today.** I measured it on 2026-12-11 with Chromium (Playwright), a fresh browser
context for each of three runs, against the live site, from a cloud container behind an agent proxy
(not a visitor's network, so read the times as relative). Time runs from `goto` until the page's
text contains "most urgent first":

| | Run 1 | Run 2 | Run 3 |
| --- | ---: | ---: | ---: |
| Time to the first list | 3,428 ms | 2,933 ms | 3,265 ms |

The requests were the same in each run (bodies as the browser decoded them, so not the bytes on
the wire, which I did not measure):

| What | Requests | Bytes |
| --- | ---: | ---: |
| The site's own files (page, script, the Prodrome and Typst modules, fonts) | 14 | 27,135,292 |
| GitHub's tree listing (the store has no `index.json`: `raw` answers 404) | 1 | 85,305 |
| The store's objects | 284 | 123,796 |

This table first said 5,070,601 bytes for the site's files. That figure leaves out the Typst module, `wasm/typst_bg.wasm`, whose
body is 22,064,360 bytes decoded (8,501,517 on the wire, gzip): the other thirteen files sum to 5,070,932. Reading the live
site's requests again with Chromium's network events (the bodies as decoded, on 2026-12-11) gives the 27,135,292 above. The target
below is that figure, the old viewer's real cost, and not the 5.07 MB of its files without its compiler.

The listing is GitHub's API, which allows 60 an hour to a visitor who is not signed in; committing
`index.json` to `roadmap-data` (`prodrome manifest`) would remove it. That is a change in the
library's repository, outside this plan.

**The new viewer** is measured by the same script, with the same stop (the list on screen), cold
cache, three runs, on the same store, and reported in the pull request of stage 1 on a fixture
served from loopback and in stage 4 on the roadmap store. The target is not to exceed the old
figures: 3.4 s, 27.1 MB of the site's files, and 124 KB of objects. The script goes in `web/e2e/`
with the other measures so the figures can be repeated.

**What the checks print**, one line `measure <name> <value>` each: `quickstart_seconds`, on the default branch, from
`nix run .#prosopon-counter` on a runner with no cache of ours until the page, its script and its module answer; `quickstart_edit_seconds`,
the same after one word of the counter changes; the bytes
of the viewer's and the typesetter's modules, as built and compressed; and the times of `web/e2e/viewer-measure.ts`, which
says what each is from and to.

## 4. Stages

Each stage is one pull request with its own checks (`cargo test`, `cargo clippy --all-targets -- -D
warnings`, `cargo fmt --check`, and `nix flake check` where the stage adds a package).

1. **The list from a fixture store.** Delivers the crate with the address type, the Prosopon
   application (model, `update`, `view`), the library revision bump, a fixture store in the crate's
   tests (synthetic ids and text: a root group, two subgroups, open and completed todos), and
   `web/run.sh viewer`. The fixture is served from loopback and read through `Get`. Checked by: a
   Rust test that drives the application through the JSON host as the example's scene test does,
   and asserts the rows are in `Plan::price` order, each with its price and its groups; a
   no-root fixture that lists in the fallback order with its notice; the address laws; an end-to-end
   scene in `web/e2e/` that opens the served page.
2. **Objects fetched and checked.** `index.json` and tree listing, bounded fetches, the check that
   leaves out a mismatched object and says which. Checked by fixtures with a tampered object, an
   object the host does not serve, a refusing host, and a pin the store does not hold.
3. **A todo's page and its history.** The route `#/todo/<id>`, groups and history. Checked by a
   scene that opens a todo of the fixture and compares its history with the library's own events.
4. **Several stores and the switch.** Two pull requests. In this repository: `join::group` and
   `join::list`, labels and waits across stores, and the measures of section 3 on the roadmap
   store. Checked by the old viewer's store fixtures (two stores with one id, a wait across stores)
   and by the measures, whose figures go in the pull request. In the library's repository: the
   change of `pages.yml` to this application's build, with the deletion of `viewer/`,
   `typst-wasm/` and the viewer's Typst package, launched by the maintainers once the measures are
   no worse than section 3's. Stage 4 is done only when both have merged.

Stage 1 leaves `crates/prosopon-slides` and the framework's crates unedited except for the workspace
member list, the lock file, and `flake.nix`'s package names, which an application adds as the slides did.
