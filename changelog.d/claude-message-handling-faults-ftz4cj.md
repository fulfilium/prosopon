# Changelog

- Breaking, a message that answers a write the model sealed (`Program::unanswered`) no longer lets in the rows that come with it: they wait when they would move what is in view, and are counted as new. What it rewrites on rows the page draws still shows at once, and a message that refuses such a write (`Program::refused`, new) is shown whole, as before. `Runtime::reading` is gone. Call `Runtime::hear(msg, Hearing::Reading, &Covered::default())` instead.
- Breaking, `Input::Context` is read at `ReadAt::Own`, not `ReadAt::Unsaid`: a context shows at once, and the asks that it makes are the person's, those of clocks included: start a clock that asks again and again from the opening or an answer, not from a context. A page that wraps `Input` to say this itself removes the wrapper and uses `Input`.
- `laws::holds_still` records the rows that `Move::Look` named, as the page drew them before the move.
