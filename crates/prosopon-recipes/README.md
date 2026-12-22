# prosopon-recipes

A box of recipes that the people who share it keep together: a list with a search field and tag chips, a recipe
with its ingredients as a checklist kept on the device, and a form in a sheet. It was written from the catalogue
(`cargo run -p catalogue` prints it) alone, to find what the catalogue and the components lack.

`web/run.sh recipes` builds and serves it. The page keeps the store of record itself, so two tabs do not share the box
and a reload starts it again.

## What the library did at phone width

- A toast is unstyled text at the foot of the page, and its "Undo" is about 21 px high.
- A sheet's body has no padding at its sides, so fields and buttons touch its edges.
- Controls touch one another unless the application gathers them with `column` or `row`.
- `button_unavailable` gives its reason to a screen reader only, so the form also says it under the field.
- The title of a sheet and of an action sheet looks like a fold, with a chevron.
- `row` does not align a labelled field with the foot of a button beside it.
