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
  `Application`, the runtime, the JSON host and `export_element!` / `export_application!`.
  It depends on nothing but `serde`, `serde_json`, `ts-rs` and the Prodrome's JSON crate, all
  behind the `host` feature.
- **`tiles`**: one tree of pages, changed by acts and arranged for a viewport. It depends on
  nothing else here.
- **`prosopon`**: the vocabulary between a page and its host: `Effect`, `Input`, `Reply`, `Sub`
  and `Slot`, each generic over what an application adds (its context, its own effects, the
  readings and keys its host keeps), and the pure parts of reading an answer.
- **`prosopon-example`**: a counter, a keyed list with a field per row, and a Typst block.
  It depends on `viewtree`, `prosopon` and the Prodrome's JSON crate alone. Its scene test
  drives it through the JSON host and checks that a reorder makes and removes no node and each
  row keeps its field and words.
- **`web/src/prosopon/`**: the DOM painter, patch delivery, the mailbox, scrolling, files, the run
  loop, the host with its drain and subscriptions, the timing measure, and the handlers of the
  effects that need nothing of an application (`effects.ts`: `Get`, `Post`, `Timer`, `Focus`,
  `Scroll`, `Copy`, `Toast`, `Offer`, `Mark`). Sources are listened to in `sources.ts`: `At`
  (through a clock port), `Frames` and `Stream`.
- **`web/src/example/`** and **`web/example/`**: the example's page and the script that builds and
  serves it.

## Dependencies point one way

```
prosopon-example -> prosopon -> viewtree -> Prodrome JSON crate
                 \-----------> viewtree
tiles
```

The Prodrome is taken by git revision, one sha, so the framework and an application read the
same specification. The repository depends on no application crate, and no application crate
is named in it. `web/test/framework.test.ts` holds the TypeScript to the same rule: files under
`web/src/prosopon/` and `web/src/example/` import only each other and the two generated files.

## The contract is declared once, in Rust

`web/src/wire/generated/viewtree.ts` and `prosopon.ts` are written by the two crates' contract
tests (`scripts/wire.sh`) and are not committed. `prosopon.ts` carries `Effect`, `Input`, `Sub`,
`Reply`, `Behind` and `Nothing` with the application's types as parameters, so an application
instantiates them in a few lines. `Slot` is not in it: it never crosses, since the host names a
slot by its handle.

## What an application supplies

The framework passes the host a table of ports: how to read, how to post, how to show a toast, and
how long an offer stays. The application also supplies the handlers of the effects that name
its own registers, address or tiles (`Again`, `Rendered`, `Go`, `Replace`, `Leave`, `Back`,
`Release`, `Press`), and the listeners for sources that read its own state (`Hold`, `Watch`).
`sources.keys` listens for the keys a `Keys` source names, since which keys a page wants is its own and
how a browser reports one is not. A framework wrapper over those would only call a port, so they stay out.

An application fixes the generic parameters once, in aliases; the example's are in
`crates/prosopon-example/src/lib.rs`.

## The example and its one command

`nix run .#prosopon-example` builds the example's program to wasm, bundles its page with the
painter and serves both on `127.0.0.1:8788`. It reads no deployment. The page gives the host its
own ports: the answer to the block's ask (the count and its square as plain words, since no Typst
compiler runs in the page), a notice, and handlers for the effects the framework leaves to an
application. The scene `web/e2e/example.test.ts` opens the served page, counts, adds two rows,
types, reorders, and checks each row kept its words.

## Not in the framework

A view tree is not a replica, a fold or a sync. Nothing here is generic over a store's schema; an
application that keeps data joins the two itself.

## Where the code came from

The first application's repository holds the history of these files before a161afd8. Its
split into this repository went in steps: the generic part of its runtime became `prosopon`; the
painter and host became `web/src/prosopon/`; the example and its page followed; the last step
was this repository, which the application then takes by revision, as it takes the Prodrome.
