# prosopon-store

A Prodrome store read in a page, and the page's store of what it writes.

- `address`, `fetch`, `list`: the address that names stores, the fetches of their objects, and the open todos read from them.
- `shelf::Shelf<H: History>`: the `viewtree::replica::Store` of a page, which holds every object on the device, which of them
  the person wrote, and the heads the store of record has said its history reaches. There is one shelf and two histories:
  - `Recorded` (any part that implements it): events printed in a Prodrome schema. The tab can fold them (`Folded`), or the
    server can compute a reading (`Answers`).
  - `history::Commands<C>`: the page's own commands, which the server's door performs or refuses in words. The tab folds
    nothing; every reading is a value the server computed (`Answers`).
