# Changelog

- A built page asks early for the typefaces of its look however its HTML is written. The build puts the `preload` links in the head of each `.html` file, after its doctype and `meta` tags, where it used to look for `<link rel="stylesheet" href="tokens.css">` (so the links no longer follow it) and added nothing, with no message, when the link was written another way. It reads the first `url()` of each `@font-face`, with either quotes or none, and stops, naming `tokens.css`, at one that it cannot read.
