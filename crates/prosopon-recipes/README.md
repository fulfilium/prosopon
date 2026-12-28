# prosopon-recipes

A box of recipes that the people who share it keep together: a list with a search field and tag chips, a recipe
with its ingredients as a checklist that lasts until a reload, and a form in a sheet. It was written from the catalogue
(`cargo run -p catalogue` prints it) alone, to find what the catalogue and the components lack.

`web/run.sh recipes` builds and serves it. The device keeps the box (`web/src/prosopon/device.ts`): a reload finds
it and asks no server for it, every tab of the device shows the same one, and "More" on the list says how it is kept
and forgets it. The page's own files still come from the server.

A change that is refused is said once in a sentence under the bar, with the recipe's title and the store's words, until
the panel is opened. Several are one sentence: "Bean soup and 1 more were not kept." The middle of the bar says it too,
on every page of the tab it was made in and until a reload. The panel under the bar lists each one with the store's
words. The row of a save opens the form as it was saved, and the row of a removal asks "Delete this recipe?" again;
"Keep it" takes that row away.

## What the library did at phone width

- Controls touch one another unless the application gathers them with `column` or `row`.
