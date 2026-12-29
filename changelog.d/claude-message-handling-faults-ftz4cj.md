# Changelog

- Breaking, `Input::Context` is read at `ReadAt::Own`, not `ReadAt::Unsaid`: a context shows at once, and the asks that it makes are the person's. A page that wraps `Input` to say this itself removes the wrapper and uses `Input`.
