# Changelog

- Breaking: a page's way back (`Back::To` with a link, of `components::page`) goes to the nearest visit of its place in the history, however many places lie between, and also when that visit is after this one; the place stands where it was left. Any other link is now a new visit that opens at its top, also one to the place just before, which used to go back. Draw a way back of your own with `Back::To`, and delete a listener that looked further back in the history.
