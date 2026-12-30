# Changelog

- A page writes its letter to the server where it reads it, at most once between two changes, and not after every change. A page that takes a long history in many steps opens sooner: in one application with about 1,500 objects, the page's thread spent 2.3 s of an opening in `Server::letter` before and 0.3 s after, and the first card came about 2 s sooner.
- Breaking: `prosopon_store::shelf::Believes::change` returns nothing, because a change writes no letter that could fail. To upgrade your own `impl Believes`, take the `Result<(), String>` and the `Ok(())` out of `change`, and write a letter where `letters` asks for it.
- With a schema whose reader keeps less than a print holds, the answer or the device line that brings such an object still does not read, and letters now leave the object and what rests on it out, so the page's later writes go on.
