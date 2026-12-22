# prosopon-recipes

A box of recipes that the people who share it keep together: a list with a search field and tag chips, a recipe
with its ingredients as a checklist kept on the device, and a form in a sheet. It was written from the catalogue
(`cargo run -p catalogue` prints it) alone, to find what the catalogue and the components lack.

`web/run.sh recipes` builds and serves it. The page keeps the store of record itself, so two tabs do not share the box
and a reload starts it again.

## What the library did at phone width

- Controls touch one another unless the application gathers them with `column` or `row`.
