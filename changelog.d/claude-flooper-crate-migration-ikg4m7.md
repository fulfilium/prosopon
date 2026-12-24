# Changelog

- Breaking, the flake no longer has the package `flooper` or the app `flooper`, so `nix run .#flooper` fails, and its dev shell no longer brings `pkg-config` or the sound card library (`alsa-lib`). The looper is in [fulfilium/flooper](https://github.com/fulfilium/flooper). `clocked::laws` gains `blocks_join`.
