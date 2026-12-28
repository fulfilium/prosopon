# Changelog

- `docs/design-machines.md` §4 says what `latest`, `queue` and `lerp` have in common: a buffer says what becomes of the values written between two reads, and the three differ in how two values are added. It says which "last" is meant, what a way that loses, repeats or reorders needs, why the looper's totals and its meter stay as they are, and how a buffer that adds is written when a program needs one. No code changes.
