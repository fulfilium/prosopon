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
        names = [ "example" "slides" ];

        # The program as a browser module. `wasm-bindgen-cli` is pinned in lockstep with the `=0.2.127` crate; nixpkgs'
        # rustc carries the wasm32 std but not its linker, so `lld` is on PATH.
        wasmOf = name:
          let
            build = "cargo build --offline --frozen --profile wasm-release --target wasm32-unknown-unknown -p prosopon-${name}";
            deps = craneLib.buildDepsOnly (common // {
              pname = "prosopon-${name}-wasm";
              nativeBuildInputs = [ pkgs.lld ];
              buildPhaseCargoCommand = build;
            });
          in
          craneLib.mkCargoDerivation (common // {
            pname = "prosopon-${name}-wasm";
            cargoArtifacts = deps;
            nativeBuildInputs = [ pkgs.lld pkgs.wasm-bindgen-cli_0_2_127 ];
            buildPhaseCargoCommand = build;
            doInstallCargoArtifacts = false;
            installPhaseCommand = ''
              wasm-bindgen --target web --out-dir "$out/web" --out-name ${name} \
                target/wasm32-unknown-unknown/wasm-release/prosopon_${name}.wasm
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

        # The page, bundled with the module and ready to serve.
        pageOf = name: pkgs.stdenv.mkDerivation {
          pname = "prosopon-${name}";
          version = "0";
          src = lib.fileset.toSource {
            root = ./.;
            fileset = lib.fileset.unions [ ./web/src/prosopon (./web/src + "/${name}") (./web + "/${name}") ./web/run.sh ./web/serve.mjs ];
          };
          nativeBuildInputs = [ pkgs.esbuild ];
          PROSOPON_WASM = "${wasmOf name}";
          PROSOPON_TS = "${prosopon-ts}";
          dontConfigure = true;
          buildPhase = ''
            runHook preBuild
            bash web/run.sh ${name} build $out
            runHook postBuild
          '';
          dontInstall = true;
          meta.description = "The Prosopon ${name} application's page and module, ready to serve";
        };

        # Builds the application and serves it on 127.0.0.1:8788; an argument names another port.
        appOf = name: {
          type = "app";
          program = toString (pkgs.writeShellScript "prosopon-${name}" ''
            exec ${pkgs.nodejs_24}/bin/node ${pageOf name}/serve.mjs ${pageOf name} "$@"
          '');
          meta.description = "Build the Prosopon ${name} application and serve it on localhost";
        };
      in
      {
        packages = { inherit prosopon-ts; default = pageOf "example"; }
          // lib.genAttrs (map (n: "prosopon-${n}") names) (n: pageOf (lib.removePrefix "prosopon-" n))
          // lib.genAttrs (map (n: "prosopon-${n}-wasm") names) (n: wasmOf (lib.removeSuffix "-wasm" (lib.removePrefix "prosopon-" n)));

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
