{
  description = "Prosopon: a page framework, with its example application";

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

        # The program as a browser module. `wasm-bindgen-cli` is pinned in lockstep with the `=0.2.127` crate; nixpkgs'
        # rustc carries the wasm32 std but not its linker, so `lld` is on PATH.
        wasmBuild = "cargo build --offline --frozen --profile wasm-release --target wasm32-unknown-unknown -p prosopon-example";
        wasmDeps = craneLib.buildDepsOnly (common // {
          pname = "prosopon-example-wasm";
          nativeBuildInputs = [ pkgs.lld ];
          buildPhaseCargoCommand = wasmBuild;
        });
        prosopon-example-wasm = craneLib.mkCargoDerivation (common // {
          pname = "prosopon-example-wasm";
          cargoArtifacts = wasmDeps;
          nativeBuildInputs = [ pkgs.lld pkgs.wasm-bindgen-cli_0_2_127 ];
          buildPhaseCargoCommand = wasmBuild;
          doInstallCargoArtifacts = false;
          installPhaseCommand = ''
            wasm-bindgen --target web --out-dir "$out/web" --out-name example \
              target/wasm32-unknown-unknown/wasm-release/prosopon_example.wasm
          '';
        });

        # The TypeScript of the contract, written by the two crates' contract tests (`scripts/wire.sh`).
        prosopon-example-ts = craneLib.mkCargoDerivation (common // {
          pname = "prosopon-example-ts";
          cargoArtifacts = null;
          buildPhaseCargoCommand = ''
            CARGO_NET_OFFLINE=true bash scripts/wire.sh "$out"
          '';
          doInstallCargoArtifacts = false;
          installPhaseCommand = ''
            test -s "$out/viewtree.ts"
            test -s "$out/prosopon.ts"
          '';
        });

        # The page, bundled with the module and ready to serve.
        prosopon-example = pkgs.stdenv.mkDerivation {
          pname = "prosopon-example";
          version = "0";
          src = lib.fileset.toSource {
            root = ./.;
            fileset = lib.fileset.unions [ ./web/src/prosopon ./web/src/example ./web/example ];
          };
          nativeBuildInputs = [ pkgs.esbuild ];
          PROSOPON_EXAMPLE_WASM = "${prosopon-example-wasm}";
          PROSOPON_EXAMPLE_TS = "${prosopon-example-ts}";
          dontConfigure = true;
          buildPhase = ''
            runHook preBuild
            bash web/example/run.sh build $out
            runHook postBuild
          '';
          dontInstall = true;
          meta.description = "The Prosopon example application's page and module, ready to serve";
        };
      in
      {
        packages = {
          inherit prosopon-example prosopon-example-wasm prosopon-example-ts;
          default = prosopon-example;
        };

        # Builds the example and serves it on 127.0.0.1:8788; an argument names another port.
        apps.prosopon-example = {
          type = "app";
          program = toString (pkgs.writeShellScript "prosopon-example" ''
            exec ${pkgs.nodejs_24}/bin/node ${prosopon-example}/serve.mjs ${prosopon-example} "$@"
          '');
          meta.description = "Build the Prosopon example application and serve it on localhost";
        };
        apps.default = self.apps.${system}.prosopon-example;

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
