# Changelog

- Breaking: a workspace is named by its declared home. A crumb of the root's row carries that page, not the page open in the workspace, so a row of tabs reads the same whatever is open. To upgrade, take a tab's name and address from its crumb's `page`, and delete the code that worked the name out from the open page.
- Breaking: `Tiles::new` refuses a home where two workspaces are declared with one page (`Unfit::Twin`). To upgrade, declare each workspace with its own page.
- `tiles::switch(&tiles, &page)` goes to the workspace declared with `page`: another one as it was left, the focused one back to its home. `tiles::go(address, &tiles)` is a press outside every page: it reads a tree as `parse` does, switches on a workspace's page and follows any other page in the focused workspace. A host that switched workspaces by its own code calls these and deletes that code. `tiles::print` now writes a whole tree where `go` would not read the bare head back as the same tree.
