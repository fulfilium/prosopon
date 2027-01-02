# components

Parts of a page that name no application: each draws one `viewtree` node from what the page lends
it, and says what a tap on it means. The page keeps every state, so a part holds none; only a
`film` has a past of its own, which the browser's side keeps.

## Use

- The stateless parts are plain functions from the caller's data to a `Node<A>`, where `A` is the caller's own message.
  A tap sends the act the caller gave, or, where a part takes a `Go<A>`, follows the link it gave (`Go::Act(a)` or
  `Go::Link(address)`). The caller's state is the only state.
- `Go::Press(when, handler)` is an act told its instant: `Handler::new(value, f)` makes it `f(value, moment)`, with the
  `Moment` at which it acts, as `Handler::new(who, Msg::Write)`. `f` captures nothing, so two can be compared. With
  `When::Release` it acts at the click, as any button, and a finger that slides off takes it back; its moment is the
  click's, so by Space on a focused button it is the key coming up, and by Enter or a key that the button names it is the
  key going down. With `When::Down` it acts as the finger or the key goes down, for a control that is played (nothing
  takes it back, and a scroll that starts on it presses it). A screen reader's click is its own moment. `Go::Act` carries
  no time.
- Any finger presses a button, also while other fingers are on the page, and a held key presses it once. A region that
  is played by several fingers at once is an element with `El::fingers(value, f)`: each `Finger` that lands on it is
  `f(value, finger)` with its id, its phase, its place in the region and its moment, and it ends once, as `Lifted` or
  `Lost`.
- `instant(moment)` writes an instant as the reader's browser does, in their zone and language, right across a change of
  the clocks. A page drawn without a browser shows nothing there.
- `label(words)` is a label's words. `button(label, go)` does one thing, in words with no box, and
  `Tone::Destructive.button(label, go)` takes something away. An action of a sheet takes the same `Tone`. No button here is
  filled: that is the main act, which `Body` alone draws. `button_unavailable(label, why)` has no handler and
  says why to a screen reader (`aria-disabled`, and the words). A press that is on its way is the host's `aria-busy`.
- `button_waiting(shows)` is a button that the view says waits, as while a browser asks for the microphone. What it shows
  says the wait; it takes no press, and `button(shows, go)` in its place is the same element.
- A button has an edge where the page sets `--control-edge` on an element around it, the property that is also the edge
  of a field. Its corners are `--r-control`.
- A button shows `Shows`: words, or `Shows::drawn(name, nodes)`, a drawing with the name a screen reader says. A drawing
  has no box of its own, so the button is the drawing: its target, its press, its ring and its corners are the drawing's.
  To make one large round button, draw a round picture and set `--r-control: var(--r-round)` around it. A screen reader
  says the name, and why a refused one is refused, and nothing inside the drawing, so a heading or a live region stands outside the button.
- What can be done on a page is said once, as `Offers`: each `Verb` (its words and its keys, a constant) with its `Can`,
  which is its message, why it cannot be done now, or the list that a second key chooses from. `offers![VERB => can]`
  writes one, and does not compile when a key stands in it twice. The page keeps a `Keyboard`, and
  `keyboard.with_sheet(offers, Msg::Keys, |keys| page)` is the page with its keys heard and the sheet that `?` opens. A
  page that wants no sheet writes `keyboard.over(offers, Msg::Keys)`, which is `Keys` too, and puts `keys.hears` on its
  outermost element: it has no `?`, no F1 and no switch for single letters. Of `Keys` everything is read: `button` draws
  one action, `button_as` draws it with a picture or has it act as the finger lands, `presses` gives it to an area,
  `line` is the line at the foot, and `rows` is every action for a palette or a menu. A key and a button go one way, so
  both do the action or both say why not.
  - A program that hears keys itself, with no page, asks the list: `offers.answer(stroke)` gives the action, or why
    it cannot be done now, or `None` where nothing answers the key, and a page acts by the same reading. Its list is
    `Offers<Command, ()>`, since it is told no instant of a press.
  - `near.then(far)` joins two lists: a key that both have is the near one's, and the far action stays in the sheet
    without it. `offers.map(Msg::Part)` lifts a part's list as `Node::map` lifts its view.
  - `Verb::NEXT`, `Verb::SEARCH`, `Verb::UNDO` and the others are the common actions, with the same keys in every
    application. The person turns single letters off in the sheet; the setting is `Keyboard::letters`, for the
    application to keep.
  - `stroke.keycap()` is a key's name as the line and the sheet write it, for a palette or a menu. On an Apple keyboard
    Command makes the chords of Control, and they are written with ⌘; a chord that no action takes stays the browser's.
  - A field keeps what is typed in it; a chord is the page's there too. Escape goes to the nearest that has it: a field
    that takes it calls `preventDefault`, as a `Keyed` field does, and the page is asked for an Escape that no field
    took. A `select` keeps its own, and under a layer of `Layers` Escape shuts the layer. A control that shows the keyboard's focus keeps its Space and Enter.
    A page under a sheet is not asked, and of the pages on a desktop of windows only the one in focus is. A held key
    acts once, unless its verb is `repeating`: then it goes on with the
    action it began, and with no other, until that action cannot be done, and the line says why.
  - An application that has `Layers` names `Keyboard::LAYER` among them, for Escape and the focus.
- `choice(said, &chosen, options, go)` picks one of a few options; `go` gives each option's act or link. `Chosen::Required`
  always has its value among the options, and its lit option takes no touch when it is an act; `Chosen::Optional` may hold none,
  and the lit one sends whatever `go` gives it, which the caller makes the act that clears. `choice_of_lines` is the same
  for options that are sentences: they stand under each other.
- `home(said, applications, opened, over, press)` is Home: for each `Application` its name, a count, a few of its things and a
  dot on what is open, which is what `opened` holds and nothing the application says. One element stands in two places: a
  column at the side where the screen is wider than high, else a bar of one row whose first button shows the column over
  the screen (`over`), with a press that the caller decides. Each name and thing is a link.
- `mention(words, leads, behind)` is one link that says what is behind it; with `Leads::Nowhere` it takes no press.
- `bottom_line(&keys, here)` is one row at the foot for the page in focus: `‹`, ↑, ↓, the place in the list, the name, the
  page's own actions, Take out and Fill, each there while `keys` offers it. It keeps one height. Where it is short of
  room the keys go first, then the name and the place, and then the row scrolls. `crates/tileshost` adds the desktop's
  verbs to the page's with `Offers::then`.
- What is chosen, lit, ticked or on has one ground, `--chosen`, and its words are ink, or a note's tone in a
  list's finished row; the chosen option has the edge of a control as well. While a press on an option, a toggle or a
  checkbox waits, its state stays drawn and it dims; a button shows a ring instead.
- `toggle(role, label, state, go)` switches one thing on or off. Its `Role` is `Pressed` (a button held down,
  `aria-pressed`) or `Switch` (`role="switch"`, `aria-checked`).
- `checkbox(label, tick, act)` is a toggle whose reading, `Tick`, has a third value, `Mixed`, which only a page sets.
  `Tick::pressed` is what a press makes of it: it cannot make `Mixed`, and a press on `Mixed` gives `On`.
- `slider(name, track, at, words, act)` is a number that a person moves between two ends. A `Track` holds the ends and the
  step between its numbers, and `Track::of(low, high, step)` answers none when no whole number of steps leads from one end
  to the other. The page holds `at`, and `words` say it with its unit, to the eye and to a screen reader. `act` hears a
  `Slid`: `Moves(n)` at each number that the finger shows, to follow at once, and `Rests(n)` when it lets go, to write
  down; a key says both. Every `n` is on the track. An arrow is a step, and Home and End go to the ends.
- `Disclosure` is a header that opens and shuts a body: a button with `aria-expanded` and `aria-controls`, a chevron,
  and, only while open, a region the caller fills (`drawn(flip, body)`; the part does not own the body). Its answer is
  `Press`. `Fold` (`Shut`, `Open`) is the page's state and is a `clocked::Part`, so folds live in one `Keyed<FoldKey, Fold>`
  and `reconcile` drops the folds whose key went.
- `unfolds(disclosure)` draws a `Disclosure` as an item of a list, a title over its facts. `.lead(control)` puts a control
  at its leading edge (of a checkbox only the box is drawn, so its label names what it ticks), `.fact(key, line)` adds a
  line under the title, words or a drawn node, `.when(time)` puts its time on the first of these lines, `.foot(controls)` adds controls under the facts, and `.draw(flip, body)`
  draws it. A shut title ends after three lines, and a chevron at its end says which way a tap goes. It is a row of `rows`.
- `sentence(telling, words)` is a paragraph, `sentence(Telling::Read, ["Belongs to ".into(), link("Ada", address), ".".into()])`:
  words that stand by themselves. `Telling` says how it is told: `Read` in the type of a page's words, `Note` in the small type of
  facts, `Status` in the same type with the role `status`, for a short state such as "Kept". A `Sentence` holds words,
  links and instants (`Moment(at).into()`), and is also each fact of a `Title`; a list of sentences joins into one.
  A paragraph is a sentence with no link. It has no margin of its own, so `column` parts paragraphs. A link is as high as
  `--tap`, as is each line that holds one, and the other lines stand as close as their type has them. A link stays on one
  line where it fits, and keeps the comma after it. One longer than a line wraps as text does, with no gap between its
  lines.
- `Title` is a thing's name over a run of facts, which `page` and `item` both take, so a recipe has one head in its list
  and on its page. `.facts(run)` takes the facts one by one and the look draws the mark between them. `.when(time)` says
  when it is or was, an instant or words such as "since May" (`Time`): it stands before the facts, and on a wide list at the
  end of the title's line. `.under(mark)` says how the thing's last write stands: "Not saved yet. Still trying." or the
  store's refusal, in the place of the time and the facts.
- `item(name).press(label, act)` is a row's button. A screen reader says the label and then the row's title, "Cancel, Pear
  porridge", so the caller gives it no name of its own.
- `item(name).current(go)` is `opens(go)` for the row whose thing is open beside the list: the ground and the edge of a
  chosen option, and `aria-current`.
- `item(name).measured(words, share)` gives an item its number: the words at its end and a bar on a scale from none to all.
  A share still to come (`Loading`) holds the bar's room empty, and one that will not come (`Error`) holds none;
  neither is the bar of none. `Places` puts more on the same scale, one
  over another: `Places::from(now).with(Sign::Short, goal).with(Sign::Before, then)` is a grey bar, the line that it falls short
  of and a circle; a line that it reaches is `Sign::Against`. The caller says what falls short. In a narrow box the bar has the whole width of the row, under
  the name and the words, and in a wide one it stands between them; the scales of a list are always equally long.
- `steps(&line, bands, ends, said)` draws a share over time as a line that is level between events. The line is a value:
  `Steps::level(share, held).then(next)`, where neighbours at one share are one stretch and every event is kept, also two at one
  moment. The caller gives each band's name and where it begins, the value and the time at both ends, and the sentence for a
  reader who does not see the line. A band's name needs a tenth of the scale. On a phone up to sixty events have 4 px each at
  least, so two of one hour stand apart; more of them share the width.
- `rows(parts)` is a list with a row for each part, `numbered(parts)` is the same with a number before each, and
  `section(heading, body)` is a heading over what it names. The part never draws the edge between two rows: the look does.
  `rows(parts).first(n, fold, flip)` is the first `n` rows, then a line that says how many more there are.
  `rows(parts).answered(answered, empty)` is the list once it is known whether its answer has come: the rows, or in their
  place what `list` shows with none.
- `list(…, answered, …, empty, …)` and `grouped` draw the rows of a traversal in one of three states: a wait, `empty`
  (words, or words and a button), or the rows.
- `waiting(said)` stands where content is coming, a page's or a region's. It shows nothing for 300 ms and then the wheel
  of a press that waits, still under reduced motion; `said` is for a screen reader alone, in one status line. A list that waits is this.
- `tiles(parts)` is cells of 8em, and `wide_tiles(parts)` cells of at least 21rem, for things that are read.
- `halves(parts)` is what a page is read by and what it leads to, beside one another on a wide screen.
- `Field` is words or a day typed in a control: a `Label` (required), a kind, the text, an optional hint and a `Said`. The
  kind's type says which keys the field hears. `Keyed` is a control of one line, whose answer is `Heard`: `Typed(text)`,
  and a plain `Enter` or `Escape`, which the browser then does nothing with. It is `Line { most }`, `Search { most }`
  (its label is drawn inside, after a magnifier, unless the page gives a prompt; the label itself is for a screen reader),
  `Digits { most }` (digits, on a phone's keyboard of digits; the text is still the person's to check) or
  `Verbatim { case, most }` (a code or a secret: the keyboard does not complete, correct or spell-check it, and `Case` says
  whether it is left `AsTyped` or set in `Capitals`). `Unkeyed` hears neither key and its answer is `Typed`
  alone: `Lines { most }` is a textarea one line high that the host grows to `most` lines and then scrolls, showing its
  last line, and keeps Enter for a new line; `Day(days)` is the browser's date input (a `Date` is read once from
  `YYYY-MM-DD`). The `most` of a `Keyed` kind is an optional limit in characters (`maxlength`). A `Said::Refused(words)` is
  drawn once, under the field, which is `aria-invalid` and `aria-describedby` it, and so is a `Said::Unfit(words)`, which
  shows once the person has left the field. The page's `id` for it is also the
  `data-field` that `Focus` names.
- `code(&code, words)` draws a `Code`, a text as a square of dark and light modules that a phone's camera reads, as a
  picture that `words` names. `Code::of(text)` refuses a text too long for one. It is dark on white in both themes.
- `film(source, label, shape)` draws a short film as a part of a page: without sound, from edge to edge, by itself and again
  at its end. Its picture has its `Shape` before it loads, and under it is a strip as high as a tap. `source` is a path the
  page's door owns. A tap on the picture stops the film and lets it go on. The strip has the same press, a line over the
  film's time, one picture back, one on, "Slow", which is a quarter of the speed, and the whole screen; nothing ever covers
  the picture. A film narrower than 24rem, as in a list on a phone, has the steps and "Slow" only on the whole screen, and
  "Slow" also while it is slow. With the focus in the film, Space stops it and the arrows go one picture back and on. It is
  as the person left it when they come back to its place. For a person who asked for less motion it starts stopped, and one
  that cannot load says so in its box.
- `field(&field, act)` draws a `Field` and turns what the control hears, `Heard` or `Typed` by its kind, into the caller's
  message with `act`. `entry(&field, act, remove)` is one of several that the person can take away, with the button beside it.
- `Settle` moves a `Share` to a new one over a time, as a circuit on the event clock that hears each frame. `shown(at)` of its
  reading is a closed form of the instant and the last `set`, so a late or skipped frame draws the same picture; `moving()`
  says whether the host must keep asking for frames. A `Share` is a number in [0, 1], made once where a number enters.
- `Layers` is one ordered stack of layers over a `Keyed<LayerId, M>`, which owns focus and keys. A layer is `Focused(opener)`
  or `Floating`; floating layers are always above focused ones, and the head is the topmost focused layer. `Push(id, layer)`,
  `Pop` (the head), `Remove(id)` and `Key(key)`, which goes to the head alone (below the head, a layer holds no focus
  and hears no key). A focused layer that goes answers `Told::Focus(opener)`, so a push and its pop leave focus where it
  was. `compose` draws the layers into one scene: a layer below the head claims no region, and a floating layer's regions
  lie under the head's, so a toast covers none of its targets. `reset` empties the stack, leaving focus on the page.
- `Sheet` is a `Disclosure` in a layer: it is lent its `Fold`, its `Edge` and the opener, and draws a scrim and the
  panel exactly while the fold is open. `Edge::Foot(inset)` stands on the keyboard and has a grabber, and it covers
  the whole window. `Edge::Head` hangs under what stays at the head of the page (`data-head`) and ends above what
  stays at its foot (`data-foot`), so a bar and tabs stay free to press while it is open. It is therefore not
  `aria-modal`, and Tab reaches the bar and the foot too, as do the keys of a list that `Keys::hears` put on one of them;
  a list on the page around them waits. A bar inside a tile is a part of the page,
  and the panel covers it. Escape, the scrim, the focus that goes in and comes back, and the way out are the same at
  both edges. How it moves is the browser's: it enters when it is drawn, follows a pull on its grabber (`pull.ts`: let
  go past `0.4` of its height, or flicked down, it is asked to shut), and leaves as a picture when it is gone
  (`leaving.ts`). `Seat` is its place in `Layers`: Escape is `Dismiss`. Its answers are `Became(Fold)`, and on
  shutting `Focus(opener)`.
- `Topline` is the one bar of a whole app, always in view: the page's way back, what the app says, and the page's act.
  `Topline::new(layer, news, fold, flip).over(place, shell, inside)` draws a page, which is then a `Shell::new(title,
  bar, body)`, under it, and the bar takes the page's two ends and the title of a page to write on. `News::Said` is one
  sentence in forms, the longest first: the bar shows the first that fits, and a screen reader hears the longest.
  A mark stands before every form: its shape is a `Matter` (nothing, under way, needs you, failed), and a stroke through
  it is `Network::Offline` (`viewtree::replica`). `News::Quiet` is the empty ring without words. No screen reader hears the mark, so the
  longest form says the same in words. A press on the middle opens or shuts the panel, a `Sheet` at `Edge::Head`, and does
  nothing else. `with_tabs` puts the app's tabs between the way back and the middle in a wide window, and in a row of
  their own in a narrow one. Where each part stands
  depends on the width of the window and the columns the app sets, never on what the parts hold. The `aside` of
  `News::Said` hangs one sentence under the bar, for news that somebody who reads the page would miss in the middle. It
  covers the page's first lines and moves none of them. Where the document scrolls, the page has room for it at its top,
  and one scroll up shows them; over a tiled page, which does not scroll, they stay covered until it goes. A press on it
  opens the panel. The app says when it is over, and gives `None` then. An app that draws its pages
  another way draws the bar and the panel by themselves: `.alone(bar, inside)`. An app whose words need other columns, or
  whose panel hangs elsewhere, says so in its stylesheet, on an element around the bar: `--topline-wide`,
  `--topline-way`, `--topline-news`, `--topline-act`, `--topline-tabs`, `--topline-tabs-room`, `--panel-wide` and
  `--panel-sides`.
- `page(title, bar, body)` is the frame of a page. `Back::To(label, go)` is its way back, whose link returns to the
  place as the person left it (`sources.address`), and `.beside(label, go)` puts one act at the other end of the same
  line. `Body::Acting(node, label, act)` gives the page its one main act: `Ok(go)` when it can be done, `Err(why)`
  when it cannot be done yet, and the act then says why. `Sheet::drawn` takes the same `Body`. A page draws the act
  beside its title, or under a title that would take more than two lines there, and a sheet at its foot.
  `Body::Writing(node, Write::new(&field, hear, label, act))` is for a page that is there to be written on: the field
  stands at the foot of the window with its act beside it, and says its label inside while it is empty.
  On a writing page the title stands after the way back; one that does not fit there stands under it, over the page's
  width, and with an act beside the way back the title is always under the two. The page keeps clear of the sides of a phone on its side
  (`env(safe-area-inset-*)`, which a browser gives to a page with `viewport-fit=cover`), and a word with no place to break
  breaks.
  `laws::one_main_act` checks that no layer has two.
- `talk(…)` draws the foci of an optic as messages, each a `Message` (who, when, what is said): a bubble for each, those of
  one person together, and a time where an hour or more lies between two. A refused message says why under its bubble and has "Try
  again", which gives the message's own key. A replica does not hold a write that the store refused, so give the optic a
  focus for what the person wrote on this device until it is kept. The person's own message is `By::Me(Reached)`: `Saved`, or
  `Further(words)` once it has got further in the program's own words ("With them"). The words stand once, under the last message they
  hold for, as "Not saved yet" does. A page with one talk opens at its end and keeps it in sight; the program does nothing for that.
  A talk shorter than its page stands at the foot, over the field, and so does what it says while it has no message. Other
  bodies read from their top.
  What is said is a `String`, a type of the program's that is `Content` (data that says how it is drawn), or a `Bubble` that
  the program has drawn itself (`Filling` is what `talk` takes). A message of data is drawn again only when it changed; a
  drawn bubble is drawn at every step, which is slow in a long talk. An answer keeps out of "1 new" when its row is there, under its
  key, from when the question is sent; `talk` says what an answer needs when another message follows it. A `Bubble` is
  `Words`, `Drawn` parts (a typeset answer, a picture, a card with its acts, steps in a `Disclosure`), or `Growing`, the
  parts so far of a message that is still being written. What a person does in it comes to the program as `Tap::Said`, and "Try again" as `Tap::Again`.
  Lines wider than the bubble scroll in it. While the end of the talk is in view, it stays there as a message grows, until the message fills the window from its first line.
  Everything in a talk was said by somebody: steps that led to an answer fold away inside it, and there is no row for a note of the program.
- `pinned(lines)` draws the lines at the foot of the window, over the end of the page, and nothing with no line;
  `line(words, acts)` is one of them: what there is to say, and the things to do about it ("No connection." beside "Try now").
  The words are the caller's. Both are `viewtree::gap`'s, which draws the line for writes that wait for the connection with them.
- `action_sheet(&sheet, &actions, pick, dismiss)` is a sheet over one to five `Action`s (a label, a `Tone` and the caller's
  value), a `menu` of `menuitem`s. For a question, `Actions::asked(words, keep)`
  says what follows under it, and puts the answer that changes nothing last, where the press that asked often was. A press on an action sends `pick(value)`; the header sends `dismiss`. The page shuts the
  sheet with `Sheet::step`.
- `Inset` is the keyboard's height, never negative: the host reads it from `visualViewport` (`sources.inset`, and
  `sources.viewport` to hear it move).
- A `Label` is words, and perhaps a count a screen reader names.
- A word has a place where it is seen and a place where it is heard. `seen_only(picture)` is passed over by a screen reader
  (it takes an element of no message, and makes it `inert`), and `heard_only(words)` and `heard_news(words)` are heard and
  not seen, the second said when it comes. `laws::seen_once_and_heard_once` checks that a view has a word once for each.
- `laws` holds the checks every part must pass: the draw is idempotent, and everything a tap lands on carries the class `tap`; a field has one label that names its
  one control, and a refusal is marked on the control, named by it and drawn once.
- `look` is the look as a function: `tokens_css(&Look)` writes every custom property that the parts read, light and dark,
  from a ramp of colour, two papers, the voices, the body size, a ratio, a unit and a corner. Its laws run over random looks: words
  read on every ground where they may stand. The numbers it shares with typst-design are in `src/typst_design.rs`, which
  `nix run .#typst-design` writes from `looks/typst-design.typ`. `PLAIN` is the default and `WARM` is the maintainer's (`docs/look.md`).
- The look follows the system. An application where the person chooses sets `data-theme="light"` or `data-theme="dark"` on
  the root element, and takes the attribute away for the system's setting; `color-scheme` follows, so the browser's own
  controls and scrollbars do too. A page's own colour that differs between the themes is one `light-dark(day, night)`, not a
  `prefers-color-scheme` block, which does not see the choice. A colour that a canvas draws cannot be one (`canvas.ts` reads
  its text): the page writes it under the selectors that `tokens.css` uses.
- `web/src/prosopon/tokens.css` is `tokens_css(&PLAIN)`, written by `tests/contract.rs`, which fails when the file is stale.
  A page links it first. An application with a look of its own links the file it wrote from its own `Look` instead.
  `web/looks/warm/` holds that of `WARM`, with its three typefaces and their licence.
- A part writes its classes as plain words, and the crate `partnames` puts the library's name before each: `view! { Div "item" }`
  in a part is `class="prosopon-item"` in the page. A page's `view!` comes from `viewtree` and writes the word as it is, so a
  page's `.item` reaches no part. The custom properties of the look keep their names: they are how a page changes a part.
- `src/components.css` is written in the same plain words, and `stylesheet::components_css()` puts the name before them.
  `scripts/wire.sh` writes the file a page links. It gives `.tap` its thumb height, `.choice` its look, `.toggle` (and, as a switch, its track), `.checkbox`, `.button`, `.fold`, `.unfolds`, `.field`, `.scale`, `.steps`, `.sheet` and `.actions` their looks,
  over the tokens, with no colour and no duration of its own.
- `components.ts`, written by `scripts/wire.sh`, holds the wire types of `Settle`, `Share`, `Inset` and `Key`.
- A view hands the CSS a number as `data-prop-x`, which the painter also sets as the custom property `--x`: the `--inset`
  of a sheet at the foot.

## Depends on

`viewtree`, with its `host` feature; `clocked` for the circuits; `scene` for `Share` and for the scene that `Layers` composes.
