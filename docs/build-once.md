# build once: a new revision of Prosopon compiles no crate that did not change

This note says what a build means here, compares two ways to keep a compiled dependency, and chooses one by numbers. The
chosen way is `nix/layers.nix`, which `flake.nix` uses for every module and program.

## What it means

A lock file is a graph of crates. The compiled form of a crate is a function of its own source, its features, the profile, the
target, the compiler with its flags, and the compiled forms of the crates it depends on. A crate with a build script also
depends on the native libraries and the environment that the script reads. In practice the path of the source is an input too,
because cargo and `rustc` write it into what they make.

**Law: a build is made again only when something it depends on changed.**

Nix keeps this law for a derivation, which it uses again whole or not at all. So the law holds for a crate only if the
derivation that holds the crate names nothing that the crate does not depend on. Before the layers, `compiledWasm` and
`programOf` put every dependency of a crate in one derivation. Prosopon's revision was one of its inputs, so each new revision
compiled Typst and the window libraries again, though neither depends on Prosopon.

- One derivation for each crate keeps the law exactly.
- A layer, one derivation for many crates, keeps it only at its border. Inside the layer, a change of one crate compiles all of
  them again.

## The two ways

**A. Layers with crane.** The registries' crates; over them the crates from git (Prosopon and the Prodrome); over them the
application. Cargo compiles all three with one command in one target directory, and finds the crates of the layers below fresh.

- The first layer may not name a revision. In its lock file, its manifests and its vendored directory, the revision that is
  locked is 40 zeros, and the branch, tag or revision that a manifest asks for is a number of 40 digits. The numbers are
  computed from `Cargo.lock`, so nobody keeps a list.
- The git crates are in the first layer as their manifests and an empty library. Cargo then resolves the features that the whole
  graph asks for, and compiles the registries' crates with them.
- Cargo's fingerprint of a registry crate holds the path of its source. The registries' directory is therefore a store path of
  its own, which both layers use.
- The names of the crates' sources are taken out of a module before `wasm-opt` and `brotli` run, by the hook with which crane
  does it in `buildPackage`. No compiler flag changes, so cargo's fingerprints stay as they are.

**B. One derivation for each crate, with `crate2nix`.** It writes `Cargo.nix` from the lock file, and nixpkgs' `buildRustCrate`
calls `rustc` for each crate. Cargo does not run.

- `buildRustCrate` does not read a profile. `opt-level`, `panic`, `lto`, `codegen-units` and `alsa-sys`'s libraries are written
  by hand, and so is the page's crate type, because `rustc` refuses `lto` for a crate that is also an `rlib`.
- It tells a build script that wasm is `unix`, and names no target features. `wasm-bindgen` then leaves out a function that its
  own program needs, and the page does not build until `CARGO_CFG_TARGET_FEATURE` is written by hand for that crate.
- `Cargo.nix` holds the revision and a hash of each of Prosopon's crates. It is either checked in and generated again at every
  new revision, or generated during evaluation, which then needs a build and the network.

## The numbers

"Today" in this section is the flake before the layers. A is a scratch version of `nix/layers.nix`. What was measured, and
where:

- The looper is another repository, which the session that wrote this could not read. A stand-in took its place: a workspace
  with a desktop program, a page and an audio worklet, on Prosopon's git crates. It locks 554 packages (the looper 577): 527
  from the registry, 8 of Prosopon and 16 of the Prodrome.
- The machine was a container with 4 cores and 15 GB of memory, not a GitHub runner. Compare the columns, not the seconds with
  those of another machine.
- "New revision" is from Prosopon `dd260040` to `1fd72676`, 54 commits and 3 pushes later, with the store warm from the first.
  No manifest and no registry crate changed between the two. That is the common case and the good one; "The borders" says what
  the others cost.
- B's "new revision" cells for `wasm` and `worklet` are the same step backwards, from `1fd72676` to `dd260040`, because the
  first run forwards had stopped on a wrong linker flag.
- Each cell is one run. A's first layer for `linux` was compiled twice more: `cargo` took 9 min 7 s and 9 min 52 s with the
  machine to itself, and 11 min 49 s beside two other builds. So read a difference of a tenth as none.
- In brackets: crates compiled, and how many of them come from the registry. For `linux`, today's flake also runs `cargo check`
  over the dependencies, so it counts some crates twice.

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
| to keep for `linux`, compressed, without the crates' sources | 488 MB | 373 + 21 MB | 354 MB in 849 paths |
| to keep for `wasm`, the same | 44 MB | 27 + 19 MB | 39 MB in 156 paths |
| on the disk of who builds, `linux` / `wasm` | 492 / 45 MB | 396 / 46 MB | 1,241 / 139 MB |
| evaluation of one output | 0.9 to 1.8 s | 1.3 to 2.0 s | 1.0 to 1.2 s, and 5 s to generate `Cargo.nix` with the git crates fetched |
| Nix written by hand | | 118 lines in the scratch version, 206 in `nix/layers.nix` | 31 lines |
| Nix generated | | none | 21,739 lines, 923 KB |
| `page_bg.wasm`, bytes | 263,727 | 263,316 | 223,365 |
| `worklet.wasm`, bytes | 25,191 | 25,127 | 25,047 |
| store paths that the page refers to | 1, with 782 MB behind it | none | none |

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

Both ways compile no registry crate at a new revision, which is what a person waits for: when no manifest changed, 664 s become
64 s or 31 s. B is half a minute faster there, because it leaves the Prodrome's 16 crates alone when only Prosopon's revision
moved. From nothing, for `linux`, A took a fifth less than B in one run each, and today's flake lies between them. That is
close, and A keeps three things that B gives up:

1. The profile is read by cargo from `Cargo.toml` alone. In B it is written a second time, by hand, and three mistakes in that
   second copy (a linker flag, `opt-level`, the target features) each cost a failed build or a module of another size in this
   trial.
2. An application checks in nothing and generates nothing at a new revision.
3. The names `wasmOf`, `bareWasmOf`, `programOf` and their arguments stay, and so does `cargoArtifacts`.

### The borders, and what each costs

- **Registry / git.** The first layer is made again when the lock file's registry packages change, when a manifest of the
  workspace changes, when a new revision changes the manifest of a git crate that is used, its version number included, or when
  a git repository moves to another URL. As today, a new nixpkgs, crane or Rust, a compiler flag and an edit of
  `.cargo/config.toml` make both layers again. The first layer is then compiled whole, about 10 minutes for `linux` here. "A
  manifest changes" is wider than the law allows: a new `[[test]]` table changes no registry crate and still makes the layer
  again. The week from 21 to 28 December, 160 pushes to the default branch, says how often that happens:
  - For an application, at least 9 and at most 15 of the 160 revisions make the first layer again. Seven changed the manifest of
    one of the eight crates of Prosopon it uses, and two more changed what the lock file says of a git crate. Six others moved
    the Prodrome's revision, and I could not read whether its manifests changed. `flake.lock` did not change in that week.
  - For this repository's own pages, the first layer changed 42 times and the second 45 times, though the set of registry
    packages in the lock file changed 7 times. The rest are new crates of the workspace, dependencies between its crates, and
    tables such as `[[test]]`. `nix/layers.nix` leaves the `[[test]]` tables out of the first layer, and 5 of the 42 changes go away
    with them. The dependencies between our own crates have to stay, because cargo resolves the features through them and compares
    them with the lock file.
- **Git / application.** A new revision compiles all git crates, the Prodrome's too: 24 crates, about half a minute more than B.
- **Between two crates of one workspace, none.** A change of the application's own code compiles all of its own crates, as
  today.
- **Between applications, none.** An application still starts from nothing once, though Prosopon has compiled most of the same
  crates. This is the brief's third complaint, and A does not answer it: the application's lock file asks for another set of
  features, so its first layer is another derivation. With B, an application could take from the cache each crate whose version
  and features are the same as Prosopon's. In A an application publishes its own first layer.

### Cases that a lock file allows

None of these is in the stand-in or in this repository. Each was built once by hand with a small workspace, and `nix/layers.nix`
treats it so:

- **A registry crate that depends on a git crate**, through `[patch.crates-io]` or `[replace]`. By the law that git source keeps
  its revision and its code in the first layer, and so does each git source that it depends on in turn. The lock file says
  which these are. A new revision of one makes the first layer again, because a registry crate depends on it.
- **A `[patch]` of a git source, or one in `.cargo/config.toml`.** The revision is taken out there too. A manifest may then ask
  for a source that is not in the lock file, and it gets a number of its own.
- **A branch or tag with a character that a lock file of version 4 encodes**, such as the `/` of `claude/x`. The name in the
  manifest is compared with the lock file's both as it is written and encoded.
- **One repository locked at two revisions, or written with two URLs.** Each is a source of its own, as for cargo.
- **A dependency or a feature named `git`.** Only the tables of dependencies are read for git sources.
- **A checkout with a `Cargo.toml` that is not a manifest, with two versions of one crate, or with a crate that names its
  workspace by a path.** Only a file that has the name of a locked crate in it is read, the version is compared too, and the
  path is followed.
- **A git crate added or removed.** The first layer is made once more: the crate is a new package in the lock file, and cargo
  needs the whole lock file to resolve the features.

## The pages of this repository

The twelve pages compile 517 registry crates when each has a layer of its own, and 75 different ones. So they share one layer:
it runs the twelve `cargo build` commands one after another, and the list is `names`, which `flake.nix` already has. A new page
changes that list, so it makes the layer again, as every new crate of the workspace does. Measured on the scratch branch, in the
same container:

- The counter from nothing, with the shared layers: 90 s. After it and the board page, the other ten pages with the example's
  program and the TypeScript: 167 s. No registry crate is compiled in any of them.
- Cargo says so itself. With `CARGO_TERM_VERBOSE=true` the board page prints 100 `Fresh` lines and 9 `Compiling` lines, all nine
  for crates of this repository. The stand-in's git layer prints `Fresh` for all 52 registry crates and `Compiling` for the 24
  git crates.
- The cost: a person who builds only the counter, with no cache, waits for the layer of all twelve, those 90 s. Before
  the layers, the counter's own dependencies took 15 s there. `quickstart_seconds` measures this case
  and rises. A person with the cache downloads the page.
- Nine of the twelve pages refer to no store path. The deck, the viewer and the source page refer to the typesetter and its
  fonts, and to nothing else.

The two typesetters are not in that layer, because it would then hold Typst, and somebody who builds the counter would wait for
it. They are one crate with two sets of features, so they share a layer of their own. Measured in the
same container with nothing compiled before: 312 s for both layers, then 106 s for the one module and 114 s for the other.

## What the cache would hold

The cache holds 5 GB in all, for this and other projects, and drops what was used longest ago. The week is that of 21 to 28
December, 162 pushes to the default branch. A size is that of the store path after `zstd -3`. A count is the number of pushes
that changed a file the product is built from; for the two layers it was made earlier, over 160 pushes:

| | one push adds at most | pushes that changed it | the week adds at most |
|---|---|---|---|
| the twelve pages, without the typesetter | 4.5 MB | 148 | 0.66 GB |
| the example's program and the TypeScript | 1.4 MB | 137 | 0.19 GB |
| the two typesetters | 27.0 MB | 55 | 1.48 GB |
| the fonts, whose recipe did not change | 0.4 MB | 0 | 0 |
| **published, in all** | **33.2 MB** | | **2.3 GB** |
| the pages' registry layer, not published | 44 MB | 42 | 1.8 GB |
| the pages' git layer, not published | 13 MB | 45 | 0.6 GB |
| the sources of the registry crates, to which the layer refers, not published | 55 MB the first time, then only new versions | not measured | not measured |

The week was a busy one, and `cache.yml` skips a push when a newer one waits, so the real sums are lower.

If the deck, the viewer and the source page each held a copy of a typesetter, about 8 MB, and a change of any crate made the
typesetters again, one push would add up to 56 MB, and the week 8 GB. Two things in `flake.nix` prevent it:

- **The three pages link to the typesetter.** A new build of a page then adds the page alone. Such a page is not complete without
  the Nix store, so `cp -rL` makes a copy for another machine. An application's page still holds its own copy.
- **The typesetters are built from the source of `typeset` alone**, with empty crates in the place of the others, because `typeset`
  depends on none of them. A change of another crate's code leaves them as they are, unless it adds or removes a program or a
  test file, because the empty crates have the same ones. A changed manifest or lock file still makes them again: 47 of the 55
  pushes. The other 8 changed only `flake.nix`, `flake.lock` or `nix/`, which often leaves the typesetters as they are, so 55 is
  the most it can be. To build each page from its own crates alone would help little: those, the manifests and the
  lock file changed in 92 to 130 of the pushes, by page.

**The layers are not published.** The registry layer of the pages changed 42 times in 160 pushes, so it would take 1.8 GB of the
5 GB in such a week and push out what people download, and it helps only somebody who edits a page here. An application's
registry layer changes only with a new revision of what it depends on, so an application does keep its layers:
`keep: .#linux.cargoArtifacts` in its CI file.

## What the person sees

- `nix run github:fulfilium/flooper#linux`, when the cache holds it: the program is downloaded and nothing is compiled.
- In a clone, after a new revision of Prosopon: cargo's `Compiling` lines name the crates of Prosopon, of the Prodrome and of
  the application, and no other. After the 9 to 15 revisions in 160 that change a manifest, they name every crate, as today.
- In a clone, after a change of the application: as today.
- No new option and no new command.

## The order of work

1. This note.
2. `nix/layers.nix` behind `wasmOf`, `bareWasmOf` and `programOf`, with their arguments unchanged, the pages' one layer and the
   typesetters' one. Three checks stay:
   - **A new revision has the same first layer**: `checks.new-revision` in `flake.nix`. It evaluates and builds nothing. It
     takes this workspace, and the same workspace with another revision of the Prodrome written into its manifests and its lock
     file, and compares the derivations of the first layer. It takes the Prodrome because this workspace has no git dependency
     on Prosopon, and the code treats every git source alike. The other revision is made up, and the check fetches the present
     checkout for it, so there is no second revision that grows old.
   - **The git layer compiles no registry crate.** The check above cannot see cargo compile them again, for example because a
     path or a flag differs. So the git layer's own build reads cargo's output and fails on a registry crate that is not fresh.
   - **A module refers to nothing in the store**: `allowedReferences` of every module, and of the pages of this repository, of
     which three may refer to the typesetter and the fonts they link to. An application's page is not checked, because its
     `assets` may name what it runs with; the modules in it are. The build
     fails when the name of a source is left in a module. crane's hook also runs by itself after the installation, where it
     would change the module after its brotli file is made and hide the fault from this check, so that run is turned off.
3. `cache.yml` publishes every page, the example's program, the typesetters and the TypeScript, and no layer. The pages are one
   output, `.#pages`, made from the list `names`, so a new page is published without an edit of `cache.yml`.
4. The looper and lalia take the new revision. A session that can read them does this, and its pull requests show "new revision"
   for the real applications.

`keep: .#linux.cargoArtifacts` in an application's CI file stays right and needs no edit: it names the git layer, which refers
to the registry layer, so both are kept.

## What went

`craneLib.buildDepsOnly` and `craneLib.vendorCargoDeps` in `flake.nix`: the layers took their place in all three functions.

Two pieces of the layers repeat what crane does, and somebody has to compare them when crane changes. `vendor` is
`vendorCargoDeps` with the registries at a path of their own. `manifestsOf` writes out `workspace = true` in a manifest, which
crane does while it builds the vendored directory. The layers need the result during evaluation, and to take it from crane they
would have to build during evaluation.

## Asked before the concept "layer"

- **Meaning.** A layer is the compiled form of the set of crates below a border.
- **Already there.** crane has one layer, `buildDepsOnly`, which takes no `cargoArtifacts` of its own, so it cannot be put on
  another. `mkCargoDerivation` and `mkDummySrc`, of which it is made, are used here directly.
- **Law.** Two workspaces that differ only in the revision of a git dependency, with the same manifests, have the same first
  layer, unless a registry crate depends on that git dependency.
- **By construction.** The first layer is a function of a lock file and manifests from which the revisions are already gone. No
  later step takes them out.
- **What goes.** The one derivation for all dependencies, once for each page.
- **Language.** "Registry layer" and "git layer", and the derivations are named so: `linux-registry` and
  `linux-git` for a program `linux`.

## Two simplicities

- **Behavior** gets simpler: a build is made again when what it depends on changed, and the exceptions are the borders above.
- **Code** gets more complicated: 206 lines of Nix that know how cargo writes a git source in a lock file and in a manifest.
  What they buy: (1) the rule for what a layer may name is said once, for modules, worklets and programs; (2) an application
  cannot build a first layer that names a revision; (3) a new revision in a minute, and one cached layer for twelve pages; (4)
  the author of an application learns nothing new; (5) a reader of `flake.nix` holds one more sentence in mind: the dependencies
  come in two layers.

## Who would say what

- **Eelco Dolstra**: list the inputs. The revision is no input of Typst, so the derivation of Typst may not name it.
- **The authors of crane and cargo**: "fresh" is cargo's word, so let cargo say it. Keep the command, the target directory and
  the source paths the same in every layer.
- **Conal Elliott**: say what a compiled crate is a function of, and both ways are ways to keep that function's results.
- **Alexis King**: take the revision away once, at the edge, and give the first layer a lock file that has none.
- **Justin Le**: the layers are a fold over the borders of the graph. With two borders, write the two applications out.
- **Edward Kmett**: one layer for each crate is the finest cut and one layer for all is the coarsest. Choose the cut by its
  price.
- **The Rust maintainers**: do not write the profile a second time.
