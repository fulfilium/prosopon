# Changelog

- A press right after a page opened counts. Until a control has stood in the document, nothing in it is new, so the first drawing is not held back for 500 ms. A press on what takes another's place later is dropped as before, also right after a move inside the page.
- Breaking, for a page that draws itself and tells `still.noted`: a look before the first drawing now makes that drawing new where the half-made page already has a control. To upgrade, ONE way: look before a redraw only once a look has been taken, as `web/src/hosts/main.ts` does.
- Breaking, for scenes that use `web/harness/`: `stands` is gone from `harness.ts`, and the harness needs no file of the page. To upgrade, ONE way: delete the import and each call; where a raw press (`page.drag`, `page.pointer`) then fails because what it presses has just moved or come, put `await new Promise((done) => setTimeout(done, 500))` before it. Delete the copies of `stay.ts` and `control.ts` from the test build.
