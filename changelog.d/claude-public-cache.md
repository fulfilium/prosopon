# Changelog

- What the default branch builds of the example page, the typesetter and the contract's TypeScript is in a public binary cache, which `flake.nix` names; Nix asks before it uses it. An application of the same owner publishes its own builds with the same workflow, `.github/workflows/cache.yml`.
