# Changelog

- `#[derive(Applications)]` of `tileshost`, on an enum with the page type of one application in each case, puts applications of different crates on one desktop of `tiles`. Each application's crate implements `tiles::Application`, which gives its name. A page prints as `/<name>` and its own print (`tiles::named`), and two applications of one name, or where one name begins the other, do not compile.
- `tileshost::Press::Link` is a press on a link in a page, in the words of the page's own application, which reads it (`tiles::Address::follow`). `Press::Go` stays for an address of the desktop.
