# Changelog

- Where the server has not answered, open a page's store with `Shelf::kept(vocabulary, writer, &genesis, &device)`.
  Its first send holds only what the device has no note of the server having, and not every object on the device.
  `server::genesis_named(name)` gives the genesis of a store that `Office::open` began by that name. Where the server
  did answer, go on with `Shelf::open`.
- Breaking: `server::opening(&genesis)` is gone. A page that opened with `Shelf::open(.., &opening(&genesis), &device)`
  calls `Shelf::kept(.., &genesis, &device)` instead.
