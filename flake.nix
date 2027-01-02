{
  description = "Prosopon: a page framework, with its applications";

  # The builds of the default branch, which `.github/workflows/cache.yml` publishes. Nix asks before it uses them.
  nixConfig = {
    extra-substituters = [ "https://bmabsout.cachix.org" ];
    extra-trusted-public-keys = [ "bmabsout.cachix.org-1:/GhCEayGQ3NHMIlJiUelQrLtHHXVdGjHtyDz32xNAo4=" ];
  };

  inputs = {
    nixpkgs.url = "github:nixos/nixpkgs/nixos-unstable";
    flake-utils.url = "github:numtide/flake-utils";
    crane.url = "github:ipetkov/crane";
  };

  outputs = { self, nixpkgs, flake-utils, crane }:
    flake-utils.lib.eachDefaultSystem (system:
      let
        pkgs = import nixpkgs { inherit system; };
        inherit (nixpkgs) lib;
        craneLib = crane.mkLib pkgs;

        # The workspace, and nothing of the page's TypeScript.
        rustFiles = lib.fileset.unions [ ./Cargo.toml ./Cargo.lock ./crates ./scripts/wire.sh ./web/src/prosopon/tokens.css ./web/src/prosopon/look.typ ./web/looks ];
        rustSrc = lib.fileset.toSource { root = ./.; fileset = rustFiles; };
        layersOf = import ./nix/layers.nix { inherit lib pkgs craneLib; };
        commonOf = src: {
          pname = "prosopon";
          version = "0";
          inherit src;
          inherit (layersOf src) cargoVendorDir;
          strictDeps = true;
          doCheck = false;
          # Every file of the store has the same time, and cargo tells by the times whether a source changed since it compiled
          # it, so it may take the empty crate that a layer compiled for the real one. Sources that are newer than the layers
          # are compiled.
          preBuild = "find . -path ./target -prune -o -type f -exec touch {} +";
        };
        common = commonOf rustSrc;

        # The applications this repository builds: each is the crate `prosopon-<name>` and the page `web/src/<name>`.
        names = [ "counter" "balancingpole" "board" "example" "slides" "viewer" "source" "tiles" "hosts" "gallery" "recipes" "talk" ];

        # The modules of this repository whose dependencies are compiled together, for the first of them that is built.
        together = [
          { name = "pages"; modules = map (n: { crate = "prosopon-${n}"; features = [ ]; }) names; }
          { name = "typesetters"; modules = [ typesetter typesetterFull ]; }
        ];

        # What `wasm-opt` is told, after its level, that a module of this compiler may use.
        wasmFeatures = lib.concatMapStringsSep " " (f: "--enable-${f}") [ "bulk-memory" "bulk-memory-opt" "sign-ext" "nontrapping-float-to-int" "mutable-globals" "multivalue" "reference-types" ];

        # A crate of the workspace at `src` compiled for the browser with its `wasm-release` profile, its dependencies in the
        # layers of `nix/layers.nix`, and then `install`, which is given the compiled file. nixpkgs' rustc carries the wasm32
        # std but not its linker, so `lld` is on PATH. What is installed names nothing in the store: the names of the crates'
        # sources, which are in the messages of their panics, are taken out of the compiled file.
        compiledWasm = { crate, features ? [ ], name, src, tools, install }:
          let
            build = { crate, features }:
              "cargo build --offline --frozen --profile wasm-release --target wasm32-unknown-unknown -p ${crate}"
              + lib.optionalString (features != [ ]) " --features ${lib.concatStringsSep "," features}";
            module = { inherit crate features; };
            shared = lib.findFirst (t: src == rustSrc && lib.elem module t.modules) { inherit name; modules = [ module ]; } together;
            args = commonOf src // { nativeBuildInputs = [ pkgs.lld ]; };
            compiled = "target/wasm32-unknown-unknown/wasm-release/${lib.replaceStrings [ "-" ] [ "_" ] crate}.wasm";
          in
          craneLib.mkCargoDerivation (args // {
            pname = "${name}-wasm";
            cargoArtifacts = (layersOf src).cargoArtifacts {
              build = lib.concatMapStringsSep "\n" build shared.modules;
              args = args // { pname = "${shared.name}-wasm"; };
            };
            nativeBuildInputs = args.nativeBuildInputs ++ [ pkgs.binaryen pkgs.brotli craneLib.removeReferencesToVendoredSourcesHook ] ++ tools;
            buildPhaseCargoCommand = build module;
            doInstallCargoArtifacts = false;
            # The hook would change the installed module, after its brotli file is made.
            doNotRemoveReferencesToVendorDir = true;
            installPhaseCommand = ''
              removeReferencesToVendoredSources ${compiled}
              ${install compiled}
            '';
            allowedReferences = [ ];
          });

        # `from` through `wasm-opt`, which drops the name section (more than half of an application's module) and shrinks the
        # code, to `$out/web/<file>`; beside it its brotli file at quality 11, which a host serves as `Content-Encoding: br`
        # and never compresses on a request, and `$out/SIZES`, the two sizes in bytes: the compressed one is what a first
        # visit pays.
        smallWasm = { level, file, from }: ''
          wasm-opt -O${level} ${wasmFeatures} -o "$out/web/${file}" "${from}"
          brotli -q 11 -o "$out/web/${file}.br" "$out/web/${file}"
          printf '${file}\t%s bytes raw\t%s bytes brotli\n' \
            "$(stat -c %s "$out/web/${file}")" "$(stat -c %s "$out/web/${file}.br")" | tee "$out/SIZES"
        '';

        # A crate as a browser module: `wasm-bindgen`'s script and wasm, in `$out/web`. `wasm-bindgen-cli` is pinned in
        # lockstep with the `=0.2.127` crate. The module is named `module`, by default its crate without the `prosopon-` of an
        # application's. `features` are the crate's cargo features, and `name` tells builds of one crate with different
        # features apart. An application outside this repository builds its own workspace with `src`, a source tree holding
        # its `Cargo.toml` and `Cargo.lock` (the default is `rustSrc`, this repository's), and names its crate by `crate` and
        # its module by `module`. `level` is what `wasm-opt` is given after `-O`: `z`, the default, for the smallest module,
        # `3` for the fastest.
        wasmOf = { crate, features ? [ ], name ? crate, module ? lib.removePrefix "prosopon-" crate, src ? rustSrc, level ? "z" }:
          compiledWasm {
            inherit crate features name src;
            tools = [ pkgs.wasm-bindgen-cli_0_2_127 ];
            install = wasm: ''
              wasm-bindgen --target web --out-dir "$out/web" --out-name ${module} ${wasm}
              ${smallWasm { inherit level; file = "${module}_bg.wasm"; from = "$out/web/${module}_bg.wasm"; }}
            '';
          };

        # A crate as a wasm module alone, `$out/web/<module>.wasm`, with no `wasm-bindgen` and no script: what an audio
        # worklet instantiates, which has no loader. The crate exports its functions itself.
        bareWasmOf = { crate, src, module ? crate, level ? "z" }:
          compiledWasm {
            inherit crate src;
            name = crate;
            tools = [ ];
            install = wasm: ''
              mkdir -p "$out/web"
              ${smallWasm { inherit level; file = "${module}.wasm"; from = wasm; }}
            '';
          };

        # A program of the workspace at `src` for this system: the binary `name` of the crate `crate`. `buildInputs` are the
        # system libraries it links, found by `pkg-config`; `libraries` are the ones it opens by name when it runs (a window
        # system's, say), which the program is wrapped to find.
        programOf = { crate, src, name ? crate, buildInputs ? [ ], libraries ? [ ] }:
          let
            args = commonOf src // {
              pname = name;
              cargoExtraArgs = "--locked -p ${crate}";
              inherit buildInputs;
              nativeBuildInputs = [ pkgs.pkg-config pkgs.makeWrapper ];
            };
          in
          craneLib.buildPackage (args // {
            cargoArtifacts = (layersOf src).cargoArtifacts { build = "cargo build --release --locked -p ${crate}"; inherit args; };
            postInstall = lib.optionalString (libraries != [ ]) ''
              for program in "$out"/bin/*; do
                wrapProgram "$program" --prefix LD_LIBRARY_PATH : ${lib.makeLibraryPath libraries}
              done
            '';
            meta.mainProgram = name;
          });

        # Runs the parts of the CI job matrix of the repository it is run in (`scripts/ci-parts.sh`).
        check = {
          type = "app";
          program = lib.getExe (pkgs.writeShellApplication {
            name = "check";
            runtimeInputs = [ pkgs.gitMinimal pkgs.yq-go ];
            text = builtins.readFile ./scripts/ci-parts.sh;
          });
          meta.description = "Run the parts of the CI job of the repository in the current directory";
        };

        # The TypeScript of the contract and the style sheet of the parts, written by `crates/wire` (`scripts/wire.sh`).
        prosopon-ts = craneLib.mkCargoDerivation (common // {
          pname = "prosopon-ts";
          cargoArtifacts = null;
          buildPhaseCargoCommand = ''
            CARGO_NET_OFFLINE=true bash scripts/wire.sh "$out"
          '';
          doInstallCargoArtifacts = false;
          installPhaseCommand = "";
        });

        # The catalogue of the library's public items, written from the workspace's source: `$out` is the text. The build fails
        # when a rule of the generator is broken.
        catalogue = craneLib.mkCargoDerivation (common // {
          pname = "catalogue";
          # The catalogue also prints the recipe box's script, its module's types and its `index.html`.
          src = lib.fileset.toSource { root = ./.; fileset = lib.fileset.unions [ rustFiles ./web/src/recipes ./web/recipes/index.html ]; };
          cargoArtifacts = null;
          buildPhaseCargoCommand = "cargo run --offline --frozen --release -p catalogue > $out";
          doInstallCargoArtifacts = false;
          installPhaseCommand = "";
        });

        # `crates/components/src/typst_design.rs`: the numbers of typst-design, at this revision, that the library's looks follow.
        typstDesign =
          let
            package = pkgs.fetchFromGitHub {
              owner = "bmabsout";
              repo = "typst-design";
              rev = "8cfd4bb6324d101dc487a5396359741ba21d05d7";
              hash = "sha256-B5noQAQnkKPByChexOopIu8NZlWNnEiZh9SEYKAhKPI=";
            };
            packages = pkgs.linkFarm "typst-packages" { "local/typst-design/0.1.0" = package; };
          in
          pkgs.runCommand "typst_design.rs" { nativeBuildInputs = [ pkgs.typst pkgs.jq pkgs.rustfmt ]; } ''
            typst eval 'query(<rust>).first().value' --package-path ${packages} \
              --in ${./crates/components/looks/typst-design.typ} | jq --raw-output . | rustfmt --edition 2024 > $out
          '';

        # The fonts of the deck and the list: DejaVu, with its hinting dropped, which Typst never runs, and its glyphs cut to the
        # scripts the pages' text is in (Latin, Greek and Cyrillic, punctuation, arrows, mathematical and other symbols).
        # A face the page does not name is served and never fetched.
        fonts = pkgs.runCommand "prosopon-fonts" { nativeBuildInputs = [ pkgs.python3Packages.fonttools ]; } ''
          mkdir -p $out
          for face in DejaVuSans DejaVuSans-Bold DejaVuSansMono; do
            pyftsubset ${pkgs.dejavu_fonts}/share/fonts/truetype/$face.ttf --no-hinting --layout-features='*' --notdef-outline \
              --name-IDs='*' --unicodes=${scripts} --output-file=$out/$face.ttf
          done
        '';
        scripts = lib.concatStringsSep "," [
          "U+0000-024F" "U+0300-036F" "U+0370-03FF" "U+0400-052F" "U+1E00-1FFF" "U+2000-23FF" "U+2400-243F" "U+25A0-27BF" "U+FB00-FB06" "U+FFFD"
        ];

        # What the deck's page and the viewer's page serve besides their programs and their own files: the typesetter, which is
        # the `typeset` crate's module, and the fonts.
        typesetter = { crate = "typeset"; features = [ ]; };
        typesetWasm = ofTypeset (wasmOf typesetter);
        # The same crate with the HTML export and the editor, which the viewer does not carry: an application that typesets
        # with Prosopon alone serves this module.
        typesetterFull = { crate = "typeset"; features = [ "html" "ide" ]; };
        # The module is run before it is an output: one that does not typeset is none, so nothing publishes it.
        typesetFullWasm = (ofTypeset (wasmOf (typesetterFull // { name = "typeset-full"; }))).overrideAttrs {
          doInstallCheck = true;
          nativeInstallCheckInputs = [ pkgs.nodejs_24 ];
          installCheckPhase = ''
            node ${./scripts/typesets.mjs} "$out/web"
          '';
        };
        # `typeset` depends on no other crate of the workspace, so its modules are built from its own source, with crane's empty
        # crates in the place of the others: a change of those does not make 27 MB of modules again.
        ofTypeset = module: module.overrideAttrs {
          src = craneLib.mkDummySrc {
            src = rustSrc;
            extraDummyScript = ''
              chmod -R u+w $out/crates/typeset/src
              cp -r --no-preserve=mode ${./crates/typeset/src}/. $out/crates/typeset/src/
            '';
          };
        };
        typeset = typesetWith typesetWasm;
        # The source field's page serves the compiler with the HTML export and the editor, and the fonts.
        typesetSource = typesetWith typesetFullWasm;
        # Links, so that a page does not hold a copy of the 20 MB module: the pages, and each new build of one, share it in the
        # store and in the cache. `linked` is what they lead to.
        typesetWith = module: pkgs.runCommand "prosopon-typeset" { passthru.linked = [ module fonts ]; } ''
          mkdir -p $out/typst
          ln -s ${module}/web/typeset.js ${module}/web/typeset_bg.wasm ${fonts}/*.ttf $out/typst/
        '';
        assets = { counter = pkgs.emptyDirectory; balancingpole = pkgs.emptyDirectory; board = pkgs.emptyDirectory; example = pkgs.emptyDirectory; slides = typeset; viewer = typeset; source = typesetSource; tiles = pkgs.emptyDirectory; hosts = pkgs.emptyDirectory; gallery = pkgs.emptyDirectory; recipes = looks.warm; talk = pkgs.emptyDirectory; };

        # A look that is not the default: its `tokens.css` and the typefaces it names with their licence, for a page to serve.
        looks = lib.mapAttrs (name: _: pkgs.runCommand "prosopon-look-${name}" { } "cp -r ${./web/looks + "/${name}"} $out") (builtins.readDir ./web/looks);

        # The page, bundled with the module and ready to serve.
        pageOf = name: pkgs.stdenv.mkDerivation {
          pname = "prosopon-${name}";
          version = "0";
          src = lib.fileset.toSource {
            root = ./.;
            fileset = lib.fileset.unions [ ./web/src/prosopon (./web/src + "/${name}") (./web + "/${name}") ./web/run.sh ./web/preload.sh ./web/serve.mjs ];
          };
          nativeBuildInputs = [ pkgs.esbuild ];
          PROSOPON_WASM = "${wasmOf { crate = "prosopon-${name}"; }}";
          PROSOPON_TS = "${prosopon-ts}";
          PROSOPON_ASSETS = "${assets.${name}}";
          dontConfigure = true;
          buildPhase = ''
            runHook preBuild
            bash web/run.sh ${name} build $out
            runHook postBuild
          '';
          dontInstall = true;
          allowedReferences = assets.${name}.linked or [ ];
          meta.description = "The Prosopon ${name} application's page and module, ready to serve";
        };

        # The page of an application outside this repository: `src` holds its `main.ts` (which reaches the framework in
        # `web/src/prosopon/` alone, as `../prosopon/...`), its `worker.ts` and `worklet.ts` if it has them, each bundled
        # as a script of its own as `web/run.sh` bundles `worker.ts`, its other TypeScript, its `<module>.d.ts` and any file the page
        # serves as it is (its HTML). The framework's TypeScript and the contract's generated types are put beside it and
        # checked and bundled with it, so the application gets the types its framework revision was tested with.
        # `wasm` is the application's `wasmOf` build, `module` the name it gave its module, and `assets` what else the page
        # serves (the typesetter and fonts of `typeset`, for instance). `components.css`, the look of `components`' parts, which `prosopon-ts` holds,
        # is served beside the page for it to link, with the `tokens.css` of `src` or else the default one and the default `look.typ`, and `serve.mjs`, the file server, to serve it. Each `.html` file at
        # the top of the page asks early for the typefaces that `tokens.css` names: the build writes the links.
        outsidePageOf = { name, src, wasm, module ? name, assets ? pkgs.emptyDirectory }:
          pkgs.stdenv.mkDerivation {
            pname = "${name}-page";
            version = "0";
            inherit src;
            nativeBuildInputs = [ pkgs.esbuild pkgs.typescript ];
            dontConfigure = true;
            dontInstall = true;
            buildPhase = ''
              runHook preBuild
              tree="$(mktemp -d)"
              mkdir -p "$tree/src/${name}" "$tree/src/prosopon" "$tree/src/wire/generated" "$out"
              cp -r --no-preserve=mode . "$tree/src/${name}/"
              cp ${./web/src/prosopon}/*.ts "$tree/src/prosopon/"
              cp ${prosopon-ts}/*.ts "$tree/src/wire/generated/"
              cp ${./web/tsconfig.json} "$tree/tsconfig.json"
              (cd "$tree" && tsc -p .)
              for script in main worker worklet; do
                [[ $script != main && ! -f "$tree/src/${name}/$script.ts" ]] || \
                  esbuild "$tree/src/${name}/$script.ts" --bundle --minify --format=esm --target=es2022 \
                    "--external:./${module}.js" --outfile="$out/$script.js"
              done
              cp --no-preserve=mode ${./web/src/prosopon/tokens.css} "$out/tokens.css"
              cp --no-preserve=mode ${./web/src/prosopon/look.typ} "$out/look.typ"
              find . -type f ! -name '*.ts' -exec cp --parents --no-preserve=mode -t "$out" {} +
              cp ${wasm}/web/${module}.js ${wasm}/web/${module}_bg.wasm "$out/"
              cp ${prosopon-ts}/components.css "$out/components.css"
              cp ${./web/serve.mjs} "$out/serve.mjs"
              cp -rL --no-preserve=mode ${assets}/. "$out/"
              bash ${./web/preload.sh} "$out"
              runHook postBuild
            '';
          };

        # Serves a built page on 127.0.0.1:8788; an argument names another port or a host:port.
        appOf = page: {
          type = "app";
          program = toString (pkgs.writeShellScript "serve-${page.pname}" ''
            exec ${pkgs.nodejs_24}/bin/node ${page}/serve.mjs ${page} "$@"
          '');
          meta.description = "Serve ${page.pname} on localhost";
        };
      in
      {
        # What an application outside this repository builds and checks itself with, as `inputs.prosopon.lib.${system}`:
        # `wasmOf`, `bareWasmOf`, `pageOf` (`outsidePageOf` above), `appOf`, `programOf` and `check`; and `looks.warm`, the `assets`
        # of a page in another look than the default.
        lib = { inherit wasmOf bareWasmOf appOf programOf check looks; pageOf = outsidePageOf; };

        checks = {
          inherit catalogue;
          # This workspace, and the same one with other revisions of what it takes from git, have one registry layer: a new
          # revision compiles no crate of a registry. Evaluating it is the check. Each other revision is fetched as the present one.
          new-revision =
            let
              present = lib.unique (lib.concatMap (p: lib.optional (lib.hasPrefix "git+" (p.source or "")) (lib.last (lib.splitString "#" p.source)))
                (lib.importTOML ./Cargo.lock).package);
              other = map (builtins.hashString "sha1") present;
              artifacts = given: (import ./nix/layers.nix ({ inherit lib pkgs craneLib; } // given) rustSrc).cargoArtifacts {
                build = "cargo build";
                args = { pname = "new-revision"; version = "0"; };
              };
              now = artifacts { };
              after = artifacts {
                read = path: lib.replaceStrings present other (lib.readFile path);
                craneLib = craneLib.overrideScope (_: prev: {
                  downloadCargoPackageFromGit = git: prev.downloadCargoPackageFromGit (git // { rev = lib.replaceStrings other present git.rev; });
                });
              };
            in
            lib.throwIf (now.drvPath == after.drvPath) "The git layer does not depend on the revisions in Cargo.lock, so this check compares nothing."
              (lib.throwIf (now.cargoArtifacts.drvPath != after.cargoArtifacts.drvPath)
                "The registry layer depends on the revision of a git source, so each new revision compiles all of it again: see nix/layers.nix."
                pkgs.emptyFile);
          typst-design = pkgs.runCommand "typst-design-is-current" { } ''
            diff -u ${./crates/components/src/typst_design.rs} ${typstDesign} || { echo "Run: nix run .#typst-design" >&2; exit 1; }
            touch $out
          '';
          # `web/preload.sh` reads CSS, and the pages it writes to may be written in any way HTML allows.
          preload = pkgs.runCommand "pages-ask-early-for-their-typefaces" { } ''
            mkdir site
            cat > site/tokens.css <<'END'
            :root { --glob: "src/*"; } /* url(none.woff2) */
            @font-face { font-family: "A}B"; src: url("a.woff2") format("woff2"), url(a.woff); }
            @FONT-FACE { src: local(B), URL( 'b.woff2' ); }
            @font-face { src: url(c.woff2) }
            END
            links='<link rel="preload" href="a.woff2" as="font" crossorigin><link rel="preload" href="b.woff2" as="font" crossorigin><link rel="preload" href="c.woff2" as="font" crossorigin>'
            # Each page is what stands before the links and what stands after them.
            page() { printf '%s%s' "$2" "$3" > site/$1.html; printf '%s%s%s' "$2" "$links" "$3" > $1.expected; }
            page usual $'<!doctype html>\n<html lang="en">\n<head>\n<meta charset="utf-8">\n' $'<link rel="stylesheet" href="tokens.css">\n'
            page other $'<!-- a > b -->\n<!DOCTYPE HTML>\n<meta content="a>b">\n' "<LINK HREF='./tokens.css' REL=stylesheet>"
            page bare "" $'<h1>No link</h1>\n<!-- not closed'
            bash ${./web/preload.sh} site
            for name in usual other bare; do cmp $name.expected site/$name.html; done
            echo '@font-face { src: url("a.woff2) }' > site/tokens.css
            if bash ${./web/preload.sh} site 2> said; then exit 1; fi
            grep -q 'site/tokens.css: an @font-face' said
            touch $out
          '';
        };

        packages = {
          inherit catalogue prosopon-ts;
          # Every page of this repository, for `cache.yml` to publish.
          pages = pkgs.linkFarm "prosopon-pages" (lib.genAttrs names pageOf);
          typeset-wasm = typesetWasm;
          typeset-full-wasm = typesetFullWasm;
          default = pageOf "example";
        }
          // lib.genAttrs (map (n: "prosopon-${n}") names) (n: pageOf (lib.removePrefix "prosopon-" n))
          // lib.genAttrs (map (n: "prosopon-${n}-wasm") names) (n: wasmOf { crate = lib.removeSuffix "-wasm" n; })
          // lib.genAttrs (map (n: "prosopon-${n}-assets") names) (n: assets.${lib.removeSuffix "-assets" (lib.removePrefix "prosopon-" n)});

        apps = lib.genAttrs (map (n: "prosopon-${n}") names) (n: appOf (pageOf (lib.removePrefix "prosopon-" n)))
          // {
            default = appOf (pageOf "example");
            inherit check;
            typst-design = {
              type = "app";
              program = toString (pkgs.writeShellScript "write-typst-design" ''
                exec install -m 644 ${typstDesign} crates/components/src/typst_design.rs
              '');
              meta.description = "Write the numbers of typst-design into the repository in the current directory";
            };
          };

        # `nodejs_24` by name, not the alias, which moves with nixpkgs.
        devShells.default = pkgs.mkShell {
          packages = with pkgs; [ cargo rustc rustfmt clippy lld wasm-bindgen-cli_0_2_127 esbuild typescript nodejs_24 chromium zbar ];
          RUST_BACKTRACE = "1";
          # The browser's fonts are the shell's: a runner has none, and chromium dies in Skia's font manager with
          # nothing to fall back to.
          FONTCONFIG_FILE = pkgs.makeFontsConf { fontDirectories = [ pkgs.dejavu_fonts.minimal ]; };
        };
      }
    );
}
