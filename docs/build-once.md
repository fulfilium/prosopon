# build once: a new revision of Prosopon compiles Prosopon and the application, and nothing else

This note says what a build means here, compares two ways to keep a compiled dependency, and chooses one by numbers. No build
file has changed yet.

## What it means

A lock file is a graph of crates. The compiled form of a crate is a function of its own source, its features, the profile, the
target, the compiler, and the compiled forms of the crates it depends on. Nothing else is an input.

**Law: a build is made again only when something it depends on changed.**

Nix keeps this law for a derivation, which it uses again whole or not at all. So the law holds for a crate only if the
derivation that holds the crate names nothing that the crate does not depend on. Today `compiledWasm` and `programOf` put every
dependency of a crate in one derivation. Prosopon's revision is one of its inputs, so each new revision compiles Typst and the
window libraries again, though neither depends on Prosopon.

- One derivation for each crate keeps the law exactly.
- A layer, one derivation for many crates, keeps it only at its border. Inside the layer, a change of one crate compiles all of
  them again.

## The two ways

**A. Layers with crane.** The registries' crates; over them the crates from git (Prosopon and the Prodrome); over them the
application. Cargo compiles all three with one command in one target directory, and finds the crates of the layers below fresh.

- The first layer may not name a revision. In its lock file, its manifests and its vendored directory, each git source has a
  placeholder for its revision: its place in the lock file, written as 40 digits. The placeholders are computed from
  `Cargo.lock`, so nobody keeps a list.
- The git crates are in the first layer as their manifests and an empty library. Cargo then resolves the features that the whole
  graph asks for, and compiles the registries' crates with them.
- Cargo's fingerprint of a registry crate holds the path of its source. The registries' directory is therefore a store path of its
  own, which both layers use.
- The names of the crates' sources are taken out of a module before `wasm-opt` and `brotli` run, by the hook with which crane
  does it in `buildPackage`. No compiler flag changes, so cargo's fingerprints stay as they are.

**B. One derivation for each crate, with `crate2nix`.** It writes `Cargo.nix` from the lock file, and nixpkgs' `buildRustCrate`
calls `rustc` for each crate. Cargo does not run.

- `buildRustCrate` does not read a profile. `opt-level`, `panic`, `lto`, `codegen-units` and `alsa-sys`'s libraries are written by
  hand, and so is the page's crate type, because `rustc` refuses `lto` for a crate that is also an `rlib`.
- It tells a build script that wasm is `unix`, and names no target features. `wasm-bindgen` then leaves out a function that its
  own program needs, and the page does not build until `CARGO_CFG_TARGET_FEATURE` is written by hand for that crate.
- `Cargo.nix` holds the revision and a hash of each of Prosopon's crates. It is either checked in and generated again at every new
  revision, or generated during evaluation, which then needs a build and the network.

## The numbers

What was measured, and where:

- The looper is another repository, which the session that wrote this could not read. A stand-in took its place: a workspace with a
  desktop program, a page and an audio worklet, on Prosopon's git crates. It locks 554 packages (the looper 577): 527 from the
  registry, 8 of Prosopon and 16 of the Prodrome.
- The machine was a container with 4 cores and 15 GB of memory, not a GitHub runner. Compare the columns, not the seconds with
  those of another machine.
- "New revision" is from Prosopon `dd260040` to `1fd72676`, 54 commits later, with the store warm from the first. Each cell is one
  run.
- In brackets: crates compiled, and how many of them come from the registry. Today's lump also runs `cargo check`, so it counts
  some crates twice.

| seconds (compiled / registry) | today | A, layers | B, per crate |
|---|---|---|---|
| **new revision**, `linux` | 664 (486 / 456) | 64 (28 / **0**) | 31 (10 / **0**) |
| **new revision**, `wasm` | 45 (77 / 52) | 34 (25 / **0**) | 25 (7 / **0**) |
| **new revision**, `worklet` | 5 (10 / 7) | 5 (3 / **0**) | 3 (2 / **0**) |
| own code, `linux` | 13 (2 / 0) | 11 (2 / 0) | 9 (2 / 0) |
| own code, `wasm` | 9 (1 / 0) | 10 (1 / 0) | 6 (1 / 0) |
| own code, `worklet` | 2 (1 / 0) | 3 (1 / 0) | 1 (1 / 0) |
| from nothing, `linux` | 688 (486 / 456) | 617 (452 / 398) | 762 (425 / 398) |
| from nothing, `wasm` | 46 (77 / 52) | 61 (101 / 52) | more than 102 (68 / 45) |
| from nothing, `worklet` | 6 (10 / 7) | 9 (12 / 7) | more than 4 (8 / 6) |

| | today | A | B |
|---|---|---|---|
| to keep for `linux`, compressed, without the crates' sources | 469 MB | 375 + 21 MB | 354 MB in 849 paths |
| to keep for `wasm`, the same | 43 MB | 27 + 19 MB | 39 MB in 156 paths |
| evaluation of one output | 0.9 to 1.8 s | 1.3 to 2.0 s | 1.0 to 1.1 s, and 11 s to generate `Cargo.nix` |
| Nix written by hand | | `nix/layers.nix`, 116 lines | 30 lines |
| Nix generated | | none | 21,739 lines, 904 KB |
| `page_bg.wasm`, bytes | 263,727 | 263,316 | 223,365 |
| `worklet.wasm`, bytes | 25,191 | 25,127 | 25,047 |
| store paths that the page refers to | 1, with 782 MB behind it | none | not checked |

- B's "from nothing" rows for `wasm` and `worklet` are low: a first run had stopped on a wrong linker flag after it had built
  some crates.
- B was timed before the last two corrections by hand (`opt-level` of the two root crates, and the page's `lto`). They touch the
  root crates and `wasm-bindgen` alone. The sizes are from after them.
- In A the two numbers are the registry layer and the git layer. Both ways and today's flake also need the sources of the
  registry crates in the store: for `linux`, 109 MB compressed. They change only when a crate's version does.
- A's builds were timed before one correction, which lets crane's hook find the registries' sources and takes the page's
  references from three to none. The sizes and the references are from after it.

**B's page is smaller because cargo leaves `lto` out of ours.** Every page here has `crate-type = ["cdylib", "rlib"]`, and cargo
drops `lto` for a crate that is also an `rlib`, without a word. With `["cdylib"]` alone, today's flake makes the stand-in's page
in 224,656 bytes, 15 % less, and B is within 1 % of that. This is a change for a pull request of its own, since the pages' tests
use the `rlib`.

## The choice: A

Both ways compile no registry crate at a new revision, which is what a person waits for: 664 s become 64 s or 31 s. B is half a
minute faster there, because it leaves the Prodrome's 16 crates alone when only Prosopon's revision moved, and it is slower
from nothing. That is close, and A keeps three things that B gives up:

1. The profile is read by cargo from `Cargo.toml`, in one place. In B it is written a second time, by hand, and three mistakes in
   that second copy (a linker flag, `opt-level`, the target features) each cost a failed build or a module of another size in this
   trial.
2. An application checks in nothing and generates nothing at a new revision.
3. The names `wasmOf`, `bareWasmOf`, `programOf` and their arguments stay, and so does `cargoArtifacts`.

### The borders, and what each costs

- **Registry / git.** The first layer is made again when the lock file's registry packages change, when a manifest of the
  workspace changes, or when a new revision changes the manifest of a git crate that is used. It is then compiled whole, 10
  minutes for `linux` here. "A manifest changes" is wider than the law allows: a new `[[test]]` table changes no registry crate
  and still makes the layer again. The week from 21 to 28 December, 160 pushes to the default branch, says how often that
  happens:
  - For an application, 7 of the 160 revisions changed the manifest of one of the eight crates it uses. Between two such
    revisions its first layer is the same.
  - For this repository's own pages, the first layer changed 42 times and the second 45 times, though the set of registry
    packages in the lock file changed 7 times. The rest are new crates of the workspace, dependencies between its crates, and
    tables such as `[[test]]`. Step 2 leaves the `[[test]]` tables out of the first layer, and 5 of the 42 changes go away with them.
    The dependencies between our own crates have to stay, because cargo resolves the features through them and compares them
    with the lock file.
- **Git / application.** A new revision compiles all git crates, the Prodrome's too: 24 crates, about half a minute more than B.
- **Between two crates of one workspace, none.** A change of the application's own code compiles all of its own crates, as today.
- **Between applications, none.** An application still starts from nothing once, though Prosopon has compiled most of the same
  crates, because its lock file asks for another set of features. Only B could share them. In A an application publishes its own
  first layer.
- Two git sources in one lock file may change places when a revision moves, because the lock file is sorted. Then the first
  layer is compiled once more. The result is still right.

## The pages of this repository

The twelve pages compile 517 registry crates when each has a layer of its own, and 75 different ones. So they share one layer: it
runs the twelve `cargo build` commands one after another, and the list is `names`, which `flake.nix` already has. Measured on
the scratch branch, in the same container:

- The counter from nothing, with the shared layers: 90 s. The other eleven pages after it: 43 s for one built alone and 167 s
  for the last ten together, and no registry crate is compiled in any of them.
- Cargo says so itself. With `CARGO_TERM_VERBOSE=true` the board page prints 100 `Fresh` lines and 9 `Compiling` lines, all nine
  for crates of this repository. The stand-in's git layer prints `Fresh` for all 52 registry crates and `Compiling` for the 24
  git crates.
- The cost: a person who builds only the counter, with no cache, waits for the layer of all twelve. Today the counter's own
  dependencies take 15 s there. `quickstart_seconds` measures this case and will rise. With the cache the page is downloaded.
- None of the twelve pages refers to a store path.

## What the cache would hold

The cache holds 5 GB in all, for this and other projects, and drops what was used longest ago. Sizes are after `zstd -3`:

| | one push adds at most | a week of 160 pushes adds at most |
|---|---|---|
| the twelve pages, the example's program and the TypeScript | 7.5 MB | 1.2 GB |
| the pages' registry layer | 44 MB, when it changed | 42 times: 1.8 GB |
| the pages' git layer | 13 MB, when it changed | 45 times: 0.6 GB |
| the sources of the registry crates, which the layer refers to | 55 MB the first time, then only new versions | not measured |

The typesetters are published today and are not in the table. The week was a busy one, and `cache.yml` skips a push when a
newer one waits, so the real sums are lower. All of it together would still be more than half of the cache.

So `cache.yml` should publish the pages and the registry layer, and not the git layer: 3.0 GB in such a week at most. A machine that
needs the git layer compiles it from the registry layer. If 1.8 GB for the registry layer is too much for the other projects, leave
that layer out too: the pages are what a person downloads, and the layer helps only somebody who edits one.

## What the person sees

- `nix run github:fulfilium/flooper#linux`, when the cache holds it: the program is downloaded and nothing is compiled.
- In a clone, after a new revision of Prosopon: cargo's `Compiling` lines name the crates of Prosopon, of the Prodrome and of the
  application, and no other.
- In a clone, after a change of the application: as today.
- No new option and no new command.

## The order of work

1. This note.
2. `nix/layers.nix` behind `wasmOf`, `bareWasmOf` and `programOf`, with their arguments unchanged, and the pages' one layer. In it, two
   checks that stay:
   - **A new revision has the same first layer.** It evaluates and builds nothing. It takes this workspace, and the same workspace
     with another revision of the Prodrome written into `Cargo.toml` and `Cargo.lock`, and compares the derivations of the first
     layer. The other revision is answered with the checkout of the present one, so the check needs no network and no second
     revision that grows old. It fails when somebody puts the revision back.
   - **A built page refers to nothing in the store.** It fails when the name of a source is left in a module.
3. `cache.yml` publishes every page and the pages' layer.
4. The looper and lalia take the new revision. A session that can read them does this, and its pull requests show "new revision"
   for the real applications.

`keep: .#linux.cargoArtifacts` in an application's CI file stays right and needs no edit: it names the git layer, which refers to
the registry layer, so both are kept.

## What we would delete

`craneLib.buildDepsOnly` and `craneLib.vendorCargoDeps` in `flake.nix`: the layers take their place in all three functions. The old
way does not stay beside the new one.

## Asked before the concept "layer"

- **Meaning.** A layer is the compiled form of the set of crates below a border.
- **Already there.** crane has one layer, `buildDepsOnly`, which takes no `cargoArtifacts` of its own, so it cannot be put on
  another. `mkCargoDerivation` and `mkDummySrc`, of which it is made, are used here directly.
- **Law.** Two workspaces that differ only in the revision of a git dependency, with the same manifests, have the same first layer.
- **By construction.** The first layer is a function of a lock file and manifests from which the revisions are already gone. No
  later step takes them out.
- **What goes.** The lump of all dependencies, once for each page.
- **Language.** "Registry layer" and "git layer", and the derivations are named so: `linux-registry`, `linux-git`.

## Two simplicities

- **Behavior** gets simpler: a build is made again when what it depends on changed, and the exceptions are the borders above.
- **Code** gets more complicated: 116 lines of Nix that know how cargo writes a git source in a lock file and in a manifest. What
  they buy: (1) the rule for what a layer may name is said once, for modules, worklets and programs; (2) an application
  cannot build a first layer that names a revision; (3) a new revision in a minute, and one cached layer for twelve pages;
  (4) the author of an application learns nothing new; (5) a reader of `flake.nix` holds one more sentence in mind: the
  dependencies come in two layers.

## Who would say what

- **Eelco Dolstra**: list the inputs. The revision is no input of Typst, so the derivation of Typst may not name it.
- **The authors of crane and cargo**: "fresh" is cargo's word, so let cargo say it. Keep the command, the target directory and the
  source paths the same in every layer.
- **Conal Elliott**: say what a compiled crate is a function of, and both ways are ways to keep that function's results.
- **Alexis King**: take the revision away once, at the edge, and give the first layer a lock file that has none.
- **Justin Le**: the layers are a fold over the borders of the graph. With two borders, write the two applications out.
- **Edward Kmett**: one layer for each crate is the finest cut and one lump is the coarsest. Choose the cut by its price.
- **The Rust maintainers**: do not write the profile a second time.
