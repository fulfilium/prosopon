# Changelog

- Breaking: a workspace is named by its declared home. A crumb of the root's row carries that page, not the page open in the workspace, so a row of tabs reads the same whatever is open. To upgrade, take a tab's name and address from its crumb's `page`, and delete the code that worked the name out from the open page.
- Breaking: `Tiles::new` refuses a home where two workspaces are declared with one page (`Unfit::Twin`). To upgrade, declare each workspace with its own page.
