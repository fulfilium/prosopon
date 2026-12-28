# Changelog

- `docs/design-machines.md` §4 says what `latest`, `queue` and `lerp` have in common: each gathers what was written between two reads, and they differ in how two values are added. It says which "last" is meant, what a way that loses, repeats or reorders needs, why a sum or a falling peak is a field of a `latest`, and how a buffer that gathers would be written when a program needs one. No code changes.
