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

  # The git sources that a registry's crate is compiled with, which `[patch.crates-io]` puts in the place of a crate: the
  # first layer depends on them, and names their revisions. With one crate of a source come its other ones, and what they depend on.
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
    sourcesOf (map (n: n.package) (builtins.genericClosure {
      startSet = map node (lib.filter (p: p ? source && !fromGit p) packages);
      operator = { package, ... }: map node
        (lib.concatMap dependency (package.dependencies or [ ] ++ lib.optional (package ? replace) package.replace)
          ++ lib.optionals (fromGit package) (lib.filter (p: p.source or "" == package.source) packages));
    }));

  sourcesOf = of: lib.unique (map (p: p.source) (lib.filter fromGit of));

  # A git source of the lock file: a URL, the branch, tag or revision that a manifest asks for, and the revision it was.
  parsed = source:
    let parts = builtins.match "([^?#]*)([?][a-z]+=)?([^#]*)#.*" source; part = lib.elemAt parts; in
    { url = part 0; key = part 1; pin = part 2; };
  pinsOf = sources: lib.unique (map (s: (parsed s).pin) sources);

  # The git sources whose revision the first layer does not name, and what stands there for the branch, tag or revision that a
  # manifest asks for: its place among the others.
  gitSources = lib.subtractLists underRegistries (sourcesOf packages);
  pins = lib.subtractLists (pinsOf underRegistries) (pinsOf gitSources);
  anyPin = pin:
    let
      # A lock file of version 4 percent-encodes the name of a branch or a tag, and one of version 3 does not.
      written = [ pin (lib.escapeURL pin) ];
      # A manifest may ask for a source that is not in the lock file, because `[patch]` replaces all that is used of it.
      place = lib.lists.findFirstIndex (p: lib.elem p written) (lib.length pins) pins;
    in
    if lib.any (p: lib.elem p written) (pinsOf underRegistries) then pin else lib.fixedWidthNumber 40 place;
  anySource = source:
    let inherit (parsed source) url key pin; in
    url + lib.optionalString (key != null) (key + anyPin pin) + "#" + lib.fixedWidthNumber 40 0;

  # `change name dependency` for each dependency of a manifest.
  mapDependencies = change: lib.mapAttrs (key: value:
    if lib.hasSuffix "dependencies" key || key == "replace" then lib.mapAttrs change value
    else if key == "workspace" then mapDependencies change value
    else if key == "target" then lib.mapAttrs (_: mapDependencies change) value
    else if key == "patch" then lib.mapAttrs (_: lib.mapAttrs change) value
    else value);

  anyRevision = {
    lock =
      let id = source: "(${lib.head (lib.splitString "#" source)})"; any = map anySource gitSources; in
      lib.replaceStrings (gitSources ++ map id gitSources) (any ++ map id any) lockText;
    manifest = mapDependencies (_: value:
      if value ? git then value // lib.mapAttrs (_: anyPin) (lib.intersectAttrs { branch = { }; tag = { }; rev = { }; } value)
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
  manifestsOf = name: packages: checkout:
    let
      # A checkout may hold manifests that are none, such as a template, so only one that has a crate's name in it is parsed.
      mentions = path:
        let text = lib.replaceStrings [ " " "\t" "\"" "'" ] [ "" "" "" "" ] (read path); in
        lib.any (p: lib.replaceStrings [ "name=${p.name}" ] [ "" ] text != text) packages;
      members = lib.filter (m: m ? package) (map (path: resolved (dirOf path) (manifestAt path))
        (lib.filter mentions (craneLib.findCargoFiles checkout).cargoTomls));
      # The workspace of a crate that is in `dir`: the first one upwards.
      workspaceAbove = dir:
        let path = "${dir}/Cargo.toml"; toml = manifestAt path; in
        if lib.pathExists path && toml ? workspace then toml.workspace else workspaceAbove (dirOf dir);
      # A manifest with what it takes from its workspace written out.
      resolved = dir: toml:
        let
          workspace = if toml.package ? workspace then (manifestAt "${dir}/${toml.package.workspace}/Cargo.toml").workspace else workspaceAbove dir;
          inherited = name: value:
            if value.workspace or false == true then
              let shared = workspace.dependencies.${name}; own = removeAttrs value [ "workspace" ]; in
              (if lib.isString shared then { version = shared; } else shared) // own
              // { features = shared.features or [ ] ++ own.features or [ ]; }
            else value;
        in
        mapDependencies inherited (removeAttrs toml [ "workspace" ]) // lib.optionalAttrs (toml ? package) {
          package = lib.mapAttrs (k: v: if v.workspace or false == true then workspace.package.${k} else v) (removeAttrs toml.package [ "workspace" ]);
        };
      crate = package:
        let
          member = lib.findFirst (m: m.package.name == package.name && m.package.version or "0.0.0" == package.version)
            (throw "no crate ${package.name} ${package.version} in ${checkout}")
            members;
          withoutDev = table: removeAttrs table [ "dev-dependencies" ];
          manifest = anyRevision.manifest (withoutDev (removeAttrs member [ "bin" "example" "test" "bench" "profile" "patch" "replace" ]) // {
            package = member.package // { build = "build.rs"; };
            target = lib.mapAttrs (_: withoutDev) (member.target or { });
          });
          library = member.lib.path or "src/lib.rs";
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
    pkgs.runCommandLocal name { } (lib.concatMapStrings crate packages);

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
  # source that stands for it. Cargo refuses two sources in one directory, and two revisions may have the same manifests, so the
  # source is in the name of the derivation too.
  manifests = lib.listToAttrs (map
    (locked:
      let
        any = anySource locked;
        directories = source: (craneLib.vendorGitDeps {
          lockPackages = map (p: p // { inherit source; }) (lib.filter (p: p.source or "" == locked) packages);
          overrideVendorGitCheckout = packages: checkout: manifestsOf "git-manifests-${builtins.hashString "sha256" any}" packages checkout.src;
        }).sources;
      in
      lib.nameValuePair (lib.head (lib.attrNames (directories any))) (lib.head (lib.attrValues (directories locked))))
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
      } // layerArgs);
      # The files besides the manifests in which a revision may stand, `[patch]` being allowed in the configuration.
      configs = lib.filter (name: lib.pathExists (src + "/${name}")) [ ".cargo/config.toml" ".cargo/config" ];
      withoutRevision = lib.cleanSourceWith {
        inherit src;
        filter = path: _: !lib.any (name: lib.hasSuffix "/${name}" path) ([ "Cargo.lock" ] ++ configs);
      };
    in
    layer "git" {
      src = dummySrc lib.id { inherit src; };
      inherit cargoVendorDir;
      cargoArtifacts = layer "registry" {
        src = dummySrc anyRevision.manifest {
          src = withoutRevision;
          cargoLock = pkgs.writeText "Cargo.lock" anyRevision.lock;
          extraDummyScript = lib.concatMapStrings
            (name: ''
              mkdir -p $out/.cargo
              cp ${craneLib.writeTOML "config.toml" (anyRevision.manifest (fromTOML (read (src + "/${name}"))))} $out/${name}
            '')
            configs;
        };
        cargoVendorDir = vendor anyRevision.lock manifests;
        cargoArtifacts = null;
      };
      # Cargo names the place of a crate unless it is from crates.io.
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
