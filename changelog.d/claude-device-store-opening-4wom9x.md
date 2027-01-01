# Changelog

- Where the server has not answered, open a page's store with `Shelf::kept(vocabulary, writer, &genesis, &device)`.
  Its first send holds only what the device has no note of the server having, and not every object on the device.
  `server::genesis_named(name)` gives the genesis of a store that `Office::open` began by that name. Where the server
  did answer, go on with `Shelf::open`.
- Breaking: `server::opening(&genesis)` is gone. A page that opened with `Shelf::open(.., &opening(&genesis), &device)`
  calls `Shelf::kept(.., &genesis, &device)` instead.
- Fixed: when the server refuses a write, it now says that it has what that write was made over. A page that reads
  computed values showed a closed thing as open where that word was missing.
- The example's browser module no longer exports `opening()`. Its flags give the office's answer in the holder,
  `holder: { Office: answer }`, and no answer beside a thread, `holder: "Thread"`.
