# Changelog

- A built page asks early for the typefaces of its look however its HTML is written. The build adds the `preload` links at the end of each `.html` file, where it used to look for `<link rel="stylesheet" href="tokens.css">` and added nothing, with no message, when the link was written another way. It also reads a font's `url()` with single quotes or none, and stops, naming `tokens.css`, at one that it cannot read.
