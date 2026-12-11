{
  description = "Prosopon: a page framework, with its applications";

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
        rustSrc = lib.fileset.toSource {
          root = ./.;
          fileset = lib.fileset.unions [ ./Cargo.toml ./Cargo.lock ./crates ./scripts/wire.sh ];
        };
        cargoVendorDir = craneLib.vendorCargoDeps { src = rustSrc; };
        common = {
          pname = "prosopon";
          version = "0";
          src = rustSrc;
          inherit cargoVendorDir;
          strictDeps = true;
          doCheck = false;
        };

        # The applications this repository builds: each is the crate `prosopon-<name>` and the page `web/src/<name>`.
        names = [ "example" "slides" "viewer" ];

        # A crate as a browser module: `wasm-bindgen`'s script and wasm, the wasm then through `wasm-opt`, which drops the name
        # section (more than half of an application's module) and shrinks the code. `wasm-bindgen-cli` is pinned in lockstep
        # with the `=0.2.127` crate; nixpkgs' rustc carries the wasm32 std but not its linker, so `lld` is on PATH. The module
        # is named for its crate without the `prosopon-` of an application's.
        wasmOf = crate:
          let
            module = lib.removePrefix "prosopon-" crate;
            build = "cargo build --offline --frozen --profile wasm-release --target wasm32-unknown-unknown -p ${crate}";
            deps = craneLib.buildDepsOnly (common // {
              pname = "${crate}-wasm";
              nativeBuildInputs = [ pkgs.lld ];
              buildPhaseCargoCommand = build;
            });
          in
          craneLib.mkCargoDerivation (common // {
            pname = "${crate}-wasm";
            cargoArtifacts = deps;
            nativeBuildInputs = [ pkgs.lld pkgs.wasm-bindgen-cli_0_2_127 pkgs.binaryen ];
            buildPhaseCargoCommand = build;
            doInstallCargoArtifacts = false;
            installPhaseCommand = ''
              wasm-bindgen --target web --out-dir "$out/web" --out-name ${module} \
                target/wasm32-unknown-unknown/wasm-release/${builtins.replaceStrings [ "-" ] [ "_" ] crate}.wasm
              wasm-opt -Oz --enable-bulk-memory --enable-bulk-memory-opt --enable-sign-ext --enable-nontrapping-float-to-int \
                --enable-mutable-globals --enable-multivalue --enable-reference-types \
                -o "$out/web/${module}_bg.wasm" "$out/web/${module}_bg.wasm"
            '';
          });

        # The TypeScript of the contract, written by the two crates' contract tests (`scripts/wire.sh`).
        prosopon-ts = craneLib.mkCargoDerivation (common // {
          pname = "prosopon-ts";
          cargoArtifacts = null;
          buildPhaseCargoCommand = ''
            CARGO_NET_OFFLINE=true bash scripts/wire.sh "$out"
          '';
          doInstallCargoArtifacts = false;
          installPhaseCommand = "";
        });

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

        # typst.ts's compiler and renderer for the browser (Apache-2.0), as npm publishes them: each a wasm-bindgen script
        # and its wasm.
        typstModule = name: hash: pkgs.fetchurl {
          url = "https://registry.npmjs.org/@myriaddreamin/${name}/-/${name}-0.7.0.tgz";
          inherit hash;
        };
        typst = pkgs.runCommand "prosopon-typst" { } ''
          mkdir -p $out/typst
          for tarball in ${typstModule "typst-ts-web-compiler" "sha512-nMwMcfOBy5pABPDuVM7/u8425SxhPUM+OJe6daqqgVOT3+neCTz4JKwx2L8XasfEHTNvd0cUI07LR9q5ADo7Gw=="} \
                         ${typstModule "typst-ts-renderer" "sha512-3sXIGxZn9MufPrPn6251DeuLf2FIEILYNzY5lX0XOJmaIYqgvQ3qpfqkCjgQD+splBvt5R1N3BuuNFrZKsHhMw=="}; do
            tar -xzf "$tarball" -C $out/typst --strip-components=2 --wildcards 'package/pkg/*_bg.wasm' 'package/pkg/typst_ts_*.mjs'
          done
          cp ${fonts}/*.ttf $out/typst/
        '';

        # What each application's page serves besides its program and its own files: the typesetter and fonts of the deck and the list.
        assets = { example = pkgs.emptyDirectory; slides = typst; viewer = typst; };

        # The page, bundled with the module and ready to serve.
        pageOf = name: pkgs.stdenv.mkDerivation {
          pname = "prosopon-${name}";
          version = "0";
          src = lib.fileset.toSource {
            root = ./.;
            fileset = lib.fileset.unions [ ./web/src/prosopon (./web/src + "/${name}") (./web + "/${name}") ./web/run.sh ./web/serve.mjs ];
          };
          nativeBuildInputs = [ pkgs.esbuild ];
          PROSOPON_WASM = "${wasmOf "prosopon-${name}"}";
          PROSOPON_TS = "${prosopon-ts}";
          PROSOPON_ASSETS = "${assets.${name}}";
          dontConfigure = true;
          buildPhase = ''
            runHook preBuild
            bash web/run.sh ${name} build $out
            runHook postBuild
          '';
          dontInstall = true;
          meta.description = "The Prosopon ${name} application's page and module, ready to serve";
        };

        # Builds the application and serves it on 127.0.0.1:8788; an argument names another port or a host:port.
        appOf = name: {
          type = "app";
          program = toString (pkgs.writeShellScript "prosopon-${name}" ''
            exec ${pkgs.nodejs_24}/bin/node ${pageOf name}/serve.mjs ${pageOf name} "$@"
          '');
          meta.description = "Build the Prosopon ${name} application and serve it on localhost";
        };
      in
      {
        packages = { inherit prosopon-ts; typeset-wasm = wasmOf "typeset"; default = pageOf "example"; }
          // lib.genAttrs (map (n: "prosopon-${n}") names) (n: pageOf (lib.removePrefix "prosopon-" n))
          // lib.genAttrs (map (n: "prosopon-${n}-wasm") names) (n: wasmOf (lib.removeSuffix "-wasm" n))
          // lib.genAttrs (map (n: "prosopon-${n}-assets") names) (n: assets.${lib.removeSuffix "-assets" (lib.removePrefix "prosopon-" n)});

        apps = lib.genAttrs (map (n: "prosopon-${n}") names) (n: appOf (lib.removePrefix "prosopon-" n))
          // { default = appOf "example"; };

        # `nodejs_24` by name, not the alias, which moves with nixpkgs.
        devShells.default = pkgs.mkShell {
          packages = with pkgs; [ cargo rustc rustfmt clippy lld wasm-bindgen-cli_0_2_127 esbuild typescript nodejs_24 chromium ];
          RUST_BACKTRACE = "1";
          # The browser's fonts are the shell's: a runner has none, and chromium dies in Skia's font manager with
          # nothing to fall back to.
          FONTCONFIG_FILE = pkgs.makeFontsConf { fontDirectories = [ pkgs.dejavu_fonts.minimal ]; };
        };
      }
    );
}
