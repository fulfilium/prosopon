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
  `Line { most }`, `Lines { most }` (a textarea one line high that the host grows to `most` lines and then scrolls, showing its
  last line), `Search { most }`, `Verbatim { case, most }` (a code or a secret: the keyboard does not complete, correct or
  spell-check it, and `Case` says whether it is left `AsTyped` or set in `Capitals`), or `Day { min }` (the browser's date
  input; a `Date` is read once from `YYYY-MM-DD`). The `most` of the three one-line kinds is an optional limit in characters
  (`maxlength`); `Lines` and `Day` take none. A `Said::Refused(words)` is drawn once, under the field, which is `aria-invalid`
  and `aria-describedby` it. Its answer is `Heard`: `Typed(text)` from every kind, and a plain `Enter` or `Escape` from the
  one-line kinds, which the browser then does nothing with. A `Lines` field keeps Enter for a new line, and a `Day` field
  leaves both keys to the date picker. The page's `id` for it is also the `data-field` that `Focus` names.
- `Button` does one thing. It is `Ready` or `Unavailable(words)`; only a `Ready` one answers a `Press` with
  `Pressed`, and an unavailable one says so to a screen reader (`aria-disabled`, and the words). A press that is on its way
  is the host's `aria-busy`, not the button's. Its press is not a click: the node
  is marked `data-gesture` (`gesture::DRIVEN`) and a `Recogniser` makes the `Press`.
- `gesture::Recogniser` is the one pointer machine, on the clock `Events`: the host's edge parses the browser into
  `PointerEvent` (down, move, up, cancel, scroll, key), and each event, with the scene lent for it, gives `Option<Gesture>`:
  `Press`, `Drag { from, to }` or `Release { velocity }`. A press is a down and an up on the node `Scene::hit` finds at the
  origin, with no move past `SLOP`; a scroll, a cancel, a second pointer or a move off the node cancels it; Enter or
  Space presses a focused node once, not on a repeat. `web/src/prosopon/pointer.ts` is the edge.
- `Settle` moves a `Share` to a new one over a time, as a machine on the host's frame clock. Its reading `shown(at)`
  is a closed form of the instant and the last `set`, so a late or skipped frame draws the same picture; `moving()`
  says whether the host must keep asking for frames. A `Share` is a number in [0, 1], made once where a number enters.
- `Layers` is one ordered stack of layers over a `Keyed<LayerId, M>`, which owns focus and keys. A layer is `Modal(opener)`
  or `Floating`; floating layers are always above modal ones, and the head is the topmost modal layer. `Push(id, layer)`,
  `Pop` (the head), `Remove(id)` and `Key(key)`, which goes to the head alone (below a modal head, a layer holds no focus
  and hears no key). A modal layer that goes answers `Told::Focus(opener)`, so a push and its pop leave focus where it
  was. `compose` draws the layers into one scene: a layer below the head claims no region, and a floating layer's regions
  lie under the head's, so a toast covers none of its targets. `reset` empties the stack, leaving focus on the page.
- `Sheet` is a `Disclosure` in a layer: it is lent its `Fold`, its share of openness (a `Settle`'s `shown`), the keyboard's
  `Inset` and the opener, and draws a scrim, a grabber and the panel while the fold is open or the share is more than
  nothing, so a closing sheet stays until it has gone. `claim` adds the scrim's region (a tap is `Dismiss`) and the
  grabber's to the page's scene. `Grab` is the pull on the grabber: past `0.4` of the panel's height, letting go is
  `Dismiss`; less, and the page's `Settle` carries the sheet back open. `Seat` is its place in `Layers`: Escape is
  `Dismiss`. Its answers are `Became(Fold)`, and on shutting `Focus(opener)`. The page starts the sheet's `Settle`
  with `Sheet::motion` when its layer is first shown (`sources.painted`), not at the flip.
- `ActionSheet<T>` is a sheet over one to five `Action`s (a label, a `Tone` and the caller's value), a `menu` of
  `menuitem`s. `Pick(index)` answers `Chose(value)` and shuts; `Dismiss` shuts.
- `Inset` is the keyboard's height, never negative: the host reads it from `visualViewport` (`sources.inset`, and
  `sources.viewport` to hear it move).
- A `Label` is words, and perhaps a count a screen reader names.
- `laws` holds the checks every part must pass: the draw is idempotent, each handler's event is
  taken by `step`, and everything a tap lands on, a node a gesture drives included, carries the class `tap`; a field has one label that names its
  one control, and a refusal is marked on the control, named by it and drawn once.
- `web/src/prosopon/tokens.css` is the look as custom properties, each with a default (colour, space, type, shape, layer, motion). Its motion block is written from
  `components::motion` by `tests/contract.rs`, which fails when the file is stale. A page links it first and overrides a token on `:root`.
- `web/src/prosopon/components.css` gives `.tap` its thumb height, `.choice` its look, `.toggle` (and, as a switch, its track), `.checkbox`, `.button`, `.fold`, `.field`, `.sheet` and `.actions` their looks,
  over the tokens, with no colour, duration or size of its own that a token names.
- `components.ts`, written by `scripts/wire.sh`, holds the wire types of `Settle`, `Share`, `PointerEvent`, `Inset` and `Key`.
- A view hands the CSS a number as `data-prop-x`, which the painter also sets as the custom property `--x`: a sheet's
  `--shown` and `--inset`.

## Depends on

`viewtree`, with its `host` feature (the machine door); `clocked` for the machine; `scene` for the hit test.
