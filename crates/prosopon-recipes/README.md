# prosopon-recipes

A box of recipes that the people who share it keep together: a list with a search field and tag chips, a recipe
with its ingredients as a checklist that lasts until a reload, and a form in a sheet. It was written from the catalogue
(`cargo run -p catalogue` prints it) alone, to find what the catalogue and the components lack.

`web/run.sh recipes` builds and serves it. The device keeps the box (`web/src/prosopon/device.ts`): a reload finds
it and asks no server for it, every tab of the device shows the same one, and "More" on the list says how it is kept
and forgets it. The page's own files still come from the server.

A change that is refused is said in the middle of the bar on every page. The panel under the bar lists each one with the
store's words, and its row opens the form as it was saved.

## What the library did at phone width

- Controls touch one another unless the application gathers them with `column` or `row`.
