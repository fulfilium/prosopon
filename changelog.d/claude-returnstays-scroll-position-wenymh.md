# Changelog

- A page that was hidden comes back with the row the reader was on where it was, and the line for news says how many rows came while it was away. It no longer goes to the first new row.
- An application that calls `show` by hand after a step of the person's deletes that call and marks the input `Person` instead; `show` is for the press on the line for news only, and the return of a hidden page is the library's own.
- Breaking: `Input::Heard` says whose it is, as `Held`, `Moved` and `Added` do, so the function that `sources.says` gives takes a second argument. To upgrade, pass `"Person"` where the person drove the source and `"Outside"` everywhere else.
- `plain.mount` takes an optional `standing`, for an application that takes its page out of the document and puts it back.
