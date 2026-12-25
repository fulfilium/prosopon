# Changelog

- A page that was hidden comes back with the row the reader was on where it was, and the line for news counts the new rows that are out of view. It no longer goes to the first new row. A talk held at its end and a field held at the top stay held.
- An application that calls `show` by hand after a step of the person's deletes that call and marks the input `Person` instead; `show` is for the press on the line for news only. One that runs a page with `run.start` itself calls `catchUp` when it shows a hidden page again. `host.mount` calls it itself when its `standing` turns from `"Hidden"` to `"Drawn"`; `plain.mount` does so only where the application gives it `standing`, since without one its page is never hidden.
- Breaking: `Input::Heard` says whose it is, as `Held` and `Changed` do, so the function that `sources.says` gives takes a second argument, and code that builds an `Input::Heard` gives it `whose`. To upgrade, say `Person` where the person drove the source and `Outside` everywhere else.
- A key that `sources.keys` hears is `Person`, so the page shows what it changes at once.
- `plain.mount` takes an optional `standing`, for an application that takes its page out of the document and puts it back.
