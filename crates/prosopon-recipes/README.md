# prosopon-recipes

A box of recipes that the people who share it keep together: a list with a search field and tag chips, a recipe with
its ingredients as a checklist kept on the device, and a form in a sheet. It was written from `CATALOGUE.md` alone, to
find what the catalogue and the components lack.

`web/run.sh recipes` builds and serves it. The page keeps the store of record itself, so two tabs do not share the box
and a reload starts it again.

## Missing pieces

The page shows `missing: …` where the first three belong.

- Card: a list row with a title and two more facts that opens when the card is tapped.
- Floating button: a press that stays at the foot of the screen while the list scrolls.
- Numbered rows: steps in order, each with its number.
- An empty list's press: `list` takes words for an empty list and no act, so "Clear" is a button under it and
  "No recipes yet" relies on the "Add" button below.
- A store of record a page hosts: `src/office.rs` and the `fetch` override in `web/src/recipes/main.ts` are by hand.

## What the library did at phone width

- `Row`'s press is an unstyled button about 21 px high.
- A toast is unstyled text at the foot of the page, and its "Undo" is about 21 px high.
- A sheet's body has no padding at its sides, so fields and buttons touch its edges.
- Controls touch one another unless the application gathers them with `column` or `row`.
- `button_unavailable` gives its reason to a screen reader only, so the form also says it under the field.
- The title of a sheet and of an action sheet looks like a fold, with a chevron.
- `row` does not align a labelled field with the foot of a button beside it.
