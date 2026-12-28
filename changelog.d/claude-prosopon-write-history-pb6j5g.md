# Changelog

- `prosopon_store::proof::Proofs` holds its checks in an `Arc`, so a server can keep an `Office<_, Signed>` behind a lock.
- `Office::over(vocabulary, writer, &genesis, &record)` opens an office over a store that another program keeps and judges. Its judge is `Elsewhere`, so it takes no send and makes no write; it answers pages with `frame` and `answer(&Sent)` and hears what that program accepted or refused through `restore`. `Office::cover` has a signing office write a signed snapshot over the tips of a history that has many of them.
- Breaking: `server::genesis(name)` is now `server::opening_named`. Call that name instead. `server::opening(&genesis)` is new, for a store that has its genesis already.
- `Update::made_over(heads)` makes the writes of an update rest on the history that `heads` name and on the person's own writes, not on what the screen shows. A store that does not hold a named head writes nothing.
- Breaking: `viewtree::replica::Store::seal` and `hold` take an `Over` where they took `&Heads`. To upgrade, pass `Over::Screen(&heads)`.
- Breaking: each of the person's own writes names the wait that it is in: `viewtree::replica::Own` and `viewtree::state::Written` have `wait`, so a row can end its wait with `Msg::End(wait, End::Back)`. To upgrade, give `wait` wherever you build or take apart a `Written` or an `Own`: a `Store` of your own sets it to the name that `waits` lists the write's wait under, or to `None`.
- `prosopon_store::thread::Thread::store()` gives the store that the thread holds, so a worker that also reads it holds it once.
- `thread.serve` takes the port that it speaks on, and `thread.over` takes what a page has of its thread (`thread.Runs`), so one worker can hold a thread beside other words, or two threads. `thread.Kept.program` asks only for what `serve` uses (`thread.Threaded`).
