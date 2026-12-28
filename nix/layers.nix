# The dependencies of a workspace, in two layers under the workspace itself: what its lock file takes from registries, and over
# it what the lock file takes from git. A new revision of a git dependency makes only the second again.
#
# `read` reads a manifest or the lock file of the workspace, and a manifest of a git source.
{ lib, pkgs, craneLib, read ? builtins.readFile }: src:
let
  lockText = read (src + "/Cargo.lock");
  packagesOf = text: let lock = fromTOML text; in lock.package ++ lock.patch.unused or [ ];
  packages = packagesOf lockText;
  fromGit = package: lib.hasPrefix "git+" (package.source or "");

  # The packages that a registry's crate is compiled with. Some of them are from git when `[patch.crates-io]` puts a git source
  # in the place of a crate; the first layer then depends on that source, and names its revision.
  underRegistries =
    let
      named = lib.groupBy (p: p.name) packages;
      # An entry of `dependencies` is a name, then a version and a source in brackets where the name alone would be ambiguous.
      dependency = entry:
        let words = lib.splitString " " entry; word = n: lib.optionalString (lib.length words > n) (lib.elemAt words n); in
        lib.filter
          (p: lib.elem (word 1) [ "" p.version ] && lib.hasPrefix (lib.removeSuffix ")" (lib.removePrefix "(" (word 2))) (p.source or ""))
          named.${word 0};
      node = package: { key = "${package.name} ${package.version} ${package.source or ""}"; inherit package; };
    in
    map (n: n.package) (builtins.genericClosure {
      startSet = map node (lib.filter (p: p ? source && !fromGit p) packages);
      operator = n: map node (lib.concatMap dependency (n.package.dependencies or [ ]));
    });

  # The git sources whose revision the first layer does not name, each with the source that stands for it there: the same URL at
  # a revision that is only its place in this list.
  gitSources =
    let sourcesOf = of: lib.unique (map (p: p.source) (lib.filter fromGit of)); in
    lib.imap0
      (i: source: rec {
        inherit source;
        id = lib.head (lib.splitString "#" source);
        rev = lib.fixedWidthNumber 40 i;
        anyId = "${lib.head (lib.splitString "?" id)}?rev=${rev}";
        any = "${anyId}#${rev}";
      })
      (lib.subtractLists (sourcesOf underRegistries) (sourcesOf packages));

  # `change name dependency` for each dependency of a manifest.
  mapDependencies = change: lib.mapAttrs (key: value:
    if lib.hasSuffix "dependencies" key then lib.mapAttrs change value
    else if key == "workspace" then mapDependencies change value
    else if key == "target" then lib.mapAttrs (_: mapDependencies change) value
    else if key == "patch" then lib.mapAttrs (_: lib.mapAttrs change) value
    else value);

  anyRevision = {
    lock = lib.replaceStrings
      (map (s: s.source) gitSources ++ map (s: "(${s.id})") gitSources)
      (map (s: s.any) gitSources ++ map (s: "(${s.anyId})") gitSources)
      lockText;
    manifest = mapDependencies (_: value:
      let
        # A lock file of version 4 percent-encodes the name of a branch or a tag, and one of version 3 does not.
        ids = map
          (write: "git+${value.git}" + lib.concatMapStrings (k: lib.optionalString (value ? ${k}) "?${k}=${write value.${k}}") [ "branch" "tag" "rev" ])
          [ lib.id lib.escapeURL ];
        sources = lib.filter (s: lib.elem s.id ids) gitSources;
      in
      if value ? git && sources != [ ]
      then removeAttrs value [ "branch" "tag" "rev" ] // { inherit (lib.head sources) rev; }
      else value);
  };

  manifestAt = path: craneLib.cleanCargoToml { cargoTomlContents = read path; };

  # crane's dummy sources of the workspace with `change` made to each manifest, and without the targets that no layer builds.
  dummySrc = change: args:
    (craneLib.overrideScope (_: _: {
      cleanCargoToml = { cargoToml }: change (removeAttrs (manifestAt cargoToml) [ "test" "bench" "example" ]);
    })).mkDummySrc args;

  # The crates `packages` of a git checkout as a vendored directory of their manifests alone, each with an empty library: what
  # cargo reads to resolve the registries' crates and their features.
  manifestsOf = packages: checkout:
    let
      members = map (path: { dir = dirOf path; toml = manifestAt path; }) (craneLib.findCargoFiles checkout).cargoTomls;
      crate = package:
        let
          member = lib.findFirst (m: (m.toml.package.name or null) == package.name) (throw "no crate ${package.name} in ${checkout}") members;
          workspace = lib.foldl' (found: m: if m.toml ? workspace && lib.hasPrefix "${m.dir}/" "${member.dir}/" then m.toml.workspace else found) { } members;
          inherited = name: value:
            if value.workspace or false == true then
              let shared = workspace.dependencies.${name}; own = removeAttrs value [ "workspace" ]; in
              (if lib.isString shared then { version = shared; } else shared) // own
              // { features = shared.features or [ ] ++ own.features or [ ]; }
            else value;
          withoutDev = table: removeAttrs table [ "dev-dependencies" ];
          toml = withoutDev (removeAttrs member.toml [ "workspace" "bin" "example" "test" "bench" "profile" "patch" ]) // {
            package = lib.mapAttrs (k: v: if v.workspace or false == true then workspace.package.${k} else v) member.toml.package // { build = "build.rs"; };
            target = lib.mapAttrs (_: withoutDev) (member.toml.target or { });
          };
          manifest = anyRevision.manifest (mapDependencies inherited toml);
          library = toml.lib.path or "src/lib.rs";
        in
        ''
          crate=$out/${package.name}-${package.version}
          mkdir -p $crate/${dirOf library}
          cp ${craneLib.writeTOML "Cargo.toml" manifest} $crate/Cargo.toml
          touch $crate/${library}
          echo 'fn main() {}' > $crate/build.rs
          echo '{"files":{},"package":null}' > $crate/.cargo-checksum.json
        '';
    in
    pkgs.runCommandLocal "git-manifests" { } (lib.concatMapStrings crate packages);

  # What crane's `vendorCargoDeps` makes of a lock file, but with the registries' crates at a path that the git sources do not
  # change: cargo compiles a crate again when its path is another. `gitDirs` stand in the place of the git sources they name.
  vendor = lock: gitDirs:
    let
      lockPackages = packagesOf lock;
      registries = craneLib.vendorCargoRegistries { inherit lockPackages; inherit (craneLib.findCargoFiles src) cargoConfigs; };
      git = craneLib.vendorGitDeps { inherit lockPackages; };
      at = sources: config: lib.replaceStrings (map (n: "${placeholder "out"}/${n}") (lib.attrNames sources)) (map toString (lib.attrValues sources)) config;
      gitSources = git.sources // gitDirs;
      sources = registries.sources // gitSources;
    in
    # crane's hook that takes the names of sources out of what is built reads the links one directory down.
    pkgs.linkFarm "vendor-cargo-deps" (sources // lib.mapAttrs' (n: lib.nameValuePair "links/${n}") sources // {
      "config.toml" = pkgs.writeText "config.toml" (at registries.sources registries.config + at gitSources git.config);
    });

  # The manifests of the git sources that the first layer does not name, each under the name crane gives the directory of the
  # source that stands for it.
  manifests = lib.listToAttrs (map
    (s:
      let
        sourcesOf = source: (craneLib.vendorGitDeps {
          lockPackages = map (p: p // { inherit source; }) (lib.filter (p: p.source or "" == s.source) packages);
          overrideVendorGitCheckout = packages: checkout: manifestsOf packages checkout.src;
        }).sources;
      in
      lib.nameValuePair (lib.head (lib.attrNames (sourcesOf s.any))) (lib.head (lib.attrValues (sourcesOf s.source))))
    gitSources);
in
rec {
  cargoVendorDir = vendor lockText { };
  # The two layers for the cargo commands `build`, `args` being what the workspace's own derivation is given.
  cargoArtifacts = { build, args }:
    let
      layer = name: layerArgs: craneLib.mkCargoDerivation (args // {
        pnameSuffix = "-${name}";
        buildPhaseCargoCommand = build;
        doInstallCargoArtifacts = true;
      } // layerArgs);
      withoutLock = lib.cleanSourceWith { inherit src; filter = path: _: baseNameOf path != "Cargo.lock"; };
    in
    layer "git" {
      src = dummySrc lib.id { inherit src; };
      inherit cargoVendorDir;
      cargoArtifacts = layer "registry" {
        src = dummySrc anyRevision.manifest { src = withoutLock; cargoLock = pkgs.writeText "Cargo.lock" anyRevision.lock; };
        cargoVendorDir = vendor anyRevision.lock manifests;
        cargoArtifacts = null;
      };
      # Cargo names the place of a crate unless it is from a registry.
      buildPhaseCargoCommand = ''
        { ${build}
        } 2>&1 | tee cargo.log
        if grep --extended-regexp '^ *Compiling [^ ]+ v[^ ]+$' cargo.log; then
          echo 'These crates are from a registry, and cargo compiled them again over the registry layer.' >&2
          exit 1
        fi
      '';
    };
}
