# components

Parts of a page that name no application: each draws one `viewtree` node from what the page lends
it, and says what a tap on it means. The page keeps every state, so a part holds none.

## Use

- `Component` is the shape of every part: `view` of a state and a lent reading, `step` of one event
  into what the part tells its page (`Out`), never an effect.
- `Choice<T>` picks one of a few options, each a button. `Chosen::Required` always has its value
  among the options, and a pick of it emits nothing; `Chosen::Optional` may hold none, and a pick of
  the chosen one clears it. `PlacedChoice<T>` is the same with each option a link that keeps its address.
- `Toggle` switches one thing on or off. Its `Role` is `Pressed` (a button held down, `aria-pressed`) or `Switch`
  (`role="switch"`, `aria-checked`). `PlacedToggle` is the link form.
- `Checkbox` is a toggle whose reading, `Tick`, has a third value, `Mixed`, which only a page sets. Its answer is
  `Became(Switch)`, so it cannot say `Mixed`; a press on `Mixed` gives `On`.
- `Disclosure` is a header that opens and shuts a body: a button with `aria-expanded` and `aria-controls`, a chevron,
  and, only while open, a region the caller fills (`drawn(flip, body)`; the part does not own the body). Its answer is
  `Press`. `Fold` (`Shut`, `Open`) is the page's state and is a `clocked::Part`, so folds live in one `Keyed<FoldKey, Fold>`
  and `reconcile` drops the folds whose key went.
- `Field` is words or a day typed in a control: a `Label` (required), a `Kind`, the text, an optional hint and a `Said`. `Kind` is
  `Line`, `Lines { most }` (a textarea one line high that the host grows to `most` lines and then scrolls, showing its last
  line), `Search`, or `Day { min }` (the browser's date input; a `Date` is read once from `YYYY-MM-DD`). A `Said::Refused(words)`
  is drawn once, under the field, which is `aria-invalid` and `aria-describedby` it. Its answer is `Typed(text)`. The page's `id`
  for it is also the `data-field` that `Focus` names.
- `Button` does one thing. It is `Ready`, `Pending` or `Unavailable(words)`; only a `Ready` one answers a `Press` with
  `Pressed`, and the other two say so to a screen reader (`aria-disabled`, and the words). Its press is not a click: the node
  is marked `data-gesture` (`gesture::DRIVEN`) and a `Recogniser` makes the `Press`.
- `gesture::Recogniser` is the one pointer machine, on the clock `Events`: the host's edge parses the browser into
  `PointerEvent` (down, move, up, cancel, scroll, key), and each event, with the scene lent for it, gives `Option<Gesture>`:
  `Press`, `Drag { from, to }` or `Release { velocity }`. A press is a down and an up on the node `Scene::hit` finds at the
  origin, with no move past `SLOP`; a scroll, a cancel, a second pointer or a move off the node cancels it; Enter or
  Space presses a focused node once, not on a repeat. `web/src/prosopon/pointer.ts` is the edge.
- `Settle` moves a `Share` to a new one over a time, as a machine on the host's frame clock. Its reading `shown(at)`
  is a closed form of the instant and the last `set`, so a late or skipped frame draws the same picture; `moving()`
  says whether the host must keep asking for frames. A `Share` is a number in [0, 1], made once where a number enters.
- A `Label` is words, and perhaps a count a screen reader names.
- `laws` holds the checks every part must pass: the draw is idempotent, each handler's event is
  taken by `step`, and everything a tap lands on, a node a gesture drives included, carries the class `tap`; and a field has one label that names its
  one control, and a refusal is marked on the control, named by it and drawn once.
- `web/src/prosopon/components.css` gives `.tap` its thumb height, `.choice` its look, `.toggle` (and, as a switch, its track), `.checkbox`, `.button`, `.fold` and `.field` their looks,
  over custom properties the page sets and with no colour of its own.
- `components.ts`, written by `scripts/wire.sh`, holds the wire types of `Settle`, `Share` and `PointerEvent`.

## Depends on

`viewtree`, with its `host` feature (the machine door); `clocked` for the machine; `scene` for the hit test.
