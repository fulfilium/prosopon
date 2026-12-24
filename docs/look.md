# The look: a function from a few chosen things to every value the parts read

Status: the functions and their laws are in `components::look`, and `tokens.css` is written from them (step 1 of §9). Button,
page, sheet, item, list, field, choice, chips, checkbox and a talk are in roles (step 2); the source field
still has its own boxes. The drawings' markup is written by hand, with some classes that no part emits yet.
`components::look` does not have the width of a voice and `on-chosen`: only look c needs them, and it is not built.

## 1. What a look means

```
Look  = colour × what the colour is for × day paper × night paper × voices
      × body × ratio × title step × unit × corners × marks × grouping
Theme = Light | Dark
look  : Look → Theme → Role → Value
```

A look is a handful of chosen things. Its meaning is a total function: for each theme it gives every role a value. A
part names a role and never a colour, a size or a distance. So two looks are two arguments to one function, and there is
one `components.css`.

The application picks the look, once, where it mounts. No part asks which look it is drawn in. Where two looks draw
different things (the marks between facts, the card round a group), the difference is a role with a value, and a value can
be "nothing".

The value of a role is **derived**, so nobody has to check it. These cannot come out: words that do not read on their
ground, a title smaller than its text, a gap inside a group wider than the gap between groups.

`crates/components/src/look.rs` is this function, and its tests hold the laws marked **tried** over random looks.
`docs/look/look.rs` is the same function as it was tried for the drawings, with look c. A law marked with a step of §9 has no
test yet.

## 2. Two pieces, and everything else is made of them

**A ramp** is a path from dark to light through one colour: `Ramp : [0, 1] → Colour`. In OKLCH it is a straight line in
lightness and chroma, and the hue turns by 15° along it. `Ramp::through(colour)` is the one ramp whose value at 0.30 is
exactly that colour. This is the maintainer's rule: colour comes from gradients, not from swatches.

**A scale** is a size and a ratio: `Scale { base, ratio }.at(n) = base · ratioⁿ`.

| Scale | base | ratio | positions |
|---|---|---|---|
| type | the body size | 1.2 (chosen) | note −1, body 0, item ½, title 3 to 5 (chosen), a layer's title two steps under it |
| space | one unit, 4 px | 2 | near 0, with 1, apart 2, section 3 |
| time | one beat, 120 ms | 1.5 | answer 0, leave 1, enter 2 |

The roles are positions on these two: a ramp, a scale, and small tables. What is left is chosen and not computed: the voices,
the corners and the marks.

### Laws of the two pieces

- `Ramp::through(c).at(0.30) = c`, for every colour `c`. **Tried.**
- Lightness never falls along a ramp. It rises along every ramp but those through black and through white, which have one
  lightness. **Tried.**
- `at(m + n) · base = at(m) · at(n)`: a step is the same step wherever it is taken. **Tried.**

## 3. Colour

A tone `d` away from the paper is the ramp at the lightness `paper ∓ d`, with its chroma held under `0.35 · distance from
white`; on a dark paper the distance is `1.6 · d` and is measured from that paper. Light and dark read the same ramp.

| Role | What it is for | Where it comes from |
|---|---|---|
| `ground`, `raised`, `sheet` | the page, a thing on it (a card, a field), a layer over it | the paper, and small steps from it. By day a sheet is the paper itself, and the scrim parts it from the page |
| `fill` | a thing at rest that can be pressed; what the other person said | the paper's own hue, 0.06 away (0.08 dark) |
| `chosen`, `on-chosen` | what this person did: chose, ticked, said | the ramp, 0.09 away (0.13 dark); in c the marker itself, with a dark ink of its own |
| `ink`, `note` | words; words beside them | the paper's hue, almost grey |
| `title`, `heading` | the names of a page and of a group | the ramp, or `ink`: the look chooses |
| `act` | the words of anything that can be pressed | the ramp, or `ink` |
| `main`, `on-main` | the one main act | the chosen colour, darker only as far as its words ask, then lighter until it stands 3:1 off its page; `ink` in c |
| `main-held` | the main act under a finger | the same ramp, 0.07 darker; in the drawings of c, nearer to the paper |
| `rule` | a mark between things | the ramp or grey |
| `edge` | the edge of a control | grey in every look, so that a refusal alone is red |
| `danger` | a refusal | a red ramp of its own, and always with a sign beside it |

`readable(ramp, start, need, grounds)` begins at the tone that the role would like and walks away from the grounds, 1% at a
time, until the words pass on **every** ground where that role may stand. A need is APCA (0.0.98G) and WCAG 2 together, and
the four needs are those of typst-design:

| Need | Lc | ratio | on the ground, a sheet, a raised thing | on `fill` and `chosen` |
|---|---|---|---|---|
| small | 90 | 7 | `ink` | |
| body | 75 | 7 | `note`, `heading`, `danger` | `ink`, `on-chosen` |
| subhead | 60 | 4.5 | `act`, `title` | `note`, `heading`, `danger`, `act`, `title`, `on-main` on `main` and `main-held` |
| headline | 45 | 3 | `edge` | `edge` |

**Law, tried.** For every colour, in both themes, every role of words passes its need on every ground where it may stand,
and `main` stands 3:1 off the ground, the sheet and a raised thing.

The law needs a paper that leaves room for ink. `Day::paper` takes a lightness of 0.955 or more and `Night::paper` one of
0.21 or less, both with a chroma of 0.02 or less. The looks are constants, so a middle grey does not compile. For the drawings the law was
tried on 4,000 random colours, in the three looks and both themes, each on the look's own paper and on a random one: 48,000
palettes. With limits of 0.93 or of 0.27 it fails. `main` was not held
against a raised thing then; now it is, over 4,096 random looks in every test run, and a night of 0.22 fails.

## 4. Type

The size of a role is a position on the type scale. The gap between two lines is always half the body size, whatever the size
of the words: `line(n) = size(n) + ½ · body`. So large words stand closer in proportion, and no role chooses a leading.

A look has five voices: `title`, `heading`, `item` (the title of a thing in a list), `read` (what the person came to read)
and `control` (what they press). A voice is a family, a weight, a width, a tracking and a case. Weight and colour part the roles before size does: an item's title is half
a step above body and heavier, and a heading is no larger than body.

Laws, **tried**: sizes rise with their step; `line(n) / size(n)` falls as the step rises; `line(n) > size(n)`. Sizes are in `rem`, so a
person's own text size scales all of them.

## 5. Space

Four distances, each twice the one before: `near` 4 px (a title and its facts), `with` 8 px (the parts of one thing),
`apart` 16 px (one thing and the next), `section` 32 px (one group and the next).

**Laws.** Each distance is wider than the one before it (**tried**). The distance inside a group is smaller than the distance
around it: `section` holds a heading and one body and brings the small distance, and a column of sections takes the large
one, so a caller sets neither. A thing 44 px tall whose words are 20 px tall brings space of its own, so the parts measure from words and not
from boxes.

In the drawings the page's words, its lists and its fields begin at one gutter (20 px); `page` and the sheet have it. Words inside a card, a field or a bubble begin at
that thing's own inset. A quiet act has no box, so its words stand on the gutter and its target reaches past it.

The inset of a bubble is two of the distances: 8 px above and below its words, 16 px beside them. The bubbles of one person
stand the near distance apart, and two people the distance between things. The round of a bubble, 18 px, is the same in
every look, because it says "somebody said this" and not whose application it is. The box of a tick and its gap are two properties of the part, `--box` and `--beside`, in
`rem`, because they go with the words; a numbered step and a row that opens stand on the same two.

## 6. Depth and motion

Depth is a role with three values: at rest, raised, over the page. Tone says it, without a shadow. The chosen part of
a choice has the outer corner less the distance between them, so the two are concentric.

| Role | Time | Curve | Under reduced motion |
|---|---|---|---|
| answers a press | at once, and 120 ms for a switch | none: the finger is already there | the tone changes, nothing shrinks |
| enters | 270 ms | fast, then slow | it is there |
| leaves | 180 ms | slow, then fast | it is gone |

The times are one beat, 120 ms, and two steps of one and a half from it (`components::motion`), so leaving is shorter
than entering for any beat. Every movement is 0 under reduced motion. What enters among other things only grows clear
in its place, so it moves nothing that a finger is on. The time that a notice stays (5 s) is a dwell and not a movement,
and reduced motion leaves it alone.

A view says only what is there. A sheet that is drawn enters, one that is gone leaves from where it is, and while a finger
holds its grabber it stands where the finger puts it. A row, a message or an opened body that comes into a page fades in
where it stands; a page that opens does not, and what a person removed is gone at once.

## 7. The parts name roles

- **The quiet look is what you get when you say nothing.** `button(label, go)` is words in the act colour, with no box.
- **Two main acts do not compile.** The filled look has no public function. The only way to write it is the act of a
  `Body`, and a `Body` has room for one: `Body::Acting(node, label, act)` on a page and in a sheet, and
  `Body::Writing(node, write)` for a field with its act at the foot (a talk). The act is a `Result`: what it does, or the reason why it
  cannot be done yet. A page inside a page would still compile. To refuse it,
  `page` would have to return a type other than `Node<A>`, and every place that puts a page into a tree would have to unwrap
  it. That costs more than it gives, so a law over the drawn tree checks it: at most one main act in each layer
  (`laws::one_main_act`).
- **The way back** is a quiet act with an arrow, and **More** is a quiet act at the other end of the same line.
- **A title stands over its facts**: `Title::new(words).facts(run)` takes the facts one by one, and the look draws the mark
  between them (a diamond in a, a dot in b and c). `item` and `page` both take a `Title`, so a thing has one head in its
  list and on its page, and a refusal stands in the same place in both.
- **A list draws its own edges**: `rows(parts)` and `numbered(parts)` give each part a row, and the look says what parts
  two rows (`Between`) and whether a list stands on a raised ground or on the page (`Group`). `section(heading, body)`
  sets a heading nearer to what it names than to what comes before.
- **Chosen, ticked and said are one role**, so the words of a chip, a checkbox and an ingredient are ink and not links.
  The ground is `chosen`, and a second sign stands beside it for an eye that does not part the two tones: a check in a chip
  and a box, the edge of a control round a chosen option, an edge in the colour of the words round a box and a switch. The
  tone, the weight and the place of the words stay, so choosing moves nothing. While a press waits, the part dims.
- **A field** is a raised ground with an edge at 3:1, the same for every kind and in both looks. The label of a search
  stands inside it. A card has no edge. Between two rows stands one rule, or space.
- **A talk** is a sequence of messages: who, when, and in which words. What stands over a
  message follows from the message before it: its time, where an hour or more lies between them, and who says it, there
  and where another person begins. So a message that comes changes itself and at most the one after it. What the person said stands at the end side on `chosen`, and what others said at the start side on `fill`;
  the first bubble of a person has one small corner at that side. A name stands over a run only when more than one other
  person writes, and a screen reader hears it always.

### What the person sees

Send, a tick and Save take at once. "On its way" and "done" look the same on purpose: the person did it, and it is there.

| | Send in a talk | Save in the form | A tick |
|---|---|---|---|
| before | the words in the field, Send filled | the form, Save filled at its foot | an empty box, words in ink |
| cannot be done yet | the field is empty and Send is quiet; a screen reader says "Write a message first" | Save is quiet, with the reason under its name: "Give it a title first", "Time is a whole number of minutes"; a field that does not fit has a red edge | does not happen |
| just tapped (within 100 ms) | Send sinks a little and darkens | Save sinks a little and darkens | the row takes the fill tone |
| on its way | the bubble stands at the end of the talk, the field is empty | the sheet leaves, the recipe has its new facts | the box is ticked, the words go to the note tone |
| not saved after 10 s | "Not saved yet. Still trying." once, at the end of the talk, in room that is always kept | the same words where the facts stand | does not happen: a tick stays on this device |
| kept, no connection | "No connection. What you write is kept here." at the foot, over the field | the same line at the foot of the page | does not happen |
| refused | a sign and the reason under the bubble ("Too many messages at once. Wait a minute."), and "Try again" | a sign and the reason where the facts stand ("Only the people of this box may change it."); Edit opens the form as the person left it, with the reason above Save | does not happen |
| done | as on its way | as on its way | as on its way |
| undone | not here: a message that was sent stays | Edit again | the same tap |

The offline line asks nothing of the reader, so it is as quiet as "Not saved yet": the note tone on the page's own ground.
Only a refusal is loud. A main act darkens under the finger today; that it sinks as well comes with motion (step 3). The way back is the quietest act of its page: words in the note tone, no fill, 44 px to the thumb.

The offline line stands at the foot of a page, which ends with room for it. A sheet covers it until the sheet leaves.
In a talk it stands on the field, so it never covers Send and never moves it.

### Orders of events

- **Two messages, one after the other.** They stand in the order in which they were tapped. "Not saved yet" is one line for
  all of them.
- **The first is refused and the second is not.** The refused one keeps its place, with its reason under it.
- **The answer was lost, and the person taps "Try again".** It sends the same message, so it can arrive once only. A message
  must carry an identity of its own from the first tap; in `talk` that is its key in the optic, "Try again" gives
  that key, and a law checks it.
- **A refusal comes while there is no connection.** Both show: the refusal is on its row and the offline line on the page.
- **A reload.** What was kept goes on its way. Refusals are gone, and with them the refused form: that is so today
  (`docs/components.md`, "refusals") and this work does not change it. Unsent text in a sheet is lost as well.
- **A second tab.** It shows what the store holds. "Not saved yet" and a refusal are seen where the person tapped.
- **Somebody else changes or deletes the recipe while the sheet is open.** The sheet stays as the person has it. Save sends
  it, and the store decides; a refusal comes back as in the table.
- **A long list.** Add stands beside the title and scrolls away with it. A person who has scrolled goes back up to add.

### Two simplicities

Behaviour gets simpler. One thing on a screen has the strong fill, and it is the main act. One tone means "you did this". A
row that opens has an arrow. One thing gets longer for the person: Add in a scrolled list, as above.

Code gets simpler where the parts read: one `components.css` with roles, and no colour in it. It gets longer where
the values come from: the functions here replace a list of values written by hand. That is worth it, because an
application changes one colour and need not check a single pair.

## 8. The three looks

| | a | b | c |
|---|---|---|---|
| for | the maintainer's own applications | the library's default | an application with a loud voice of its own |
| colour | maroon, in titles, acts and marks | blue, in acts alone | a marker's yellow-green, only under what the person did |
| paper | warm | cool, near white; groups on cards | white |
| type | Crimson Pro titles, a cut of Source Serif 4 for text, of Source Sans 3 for controls | the device's own typeface | a cut of Mona Sans, narrow and heavy in titles |
| type ratio | 1.2 | 1.2 | 1.25 |
| marks | dashed rules, diamonds | hairlines, dots | hairlines, square corners |
| typefaces served | 67,992 bytes | 0 | 65,812 bytes |

The typefaces are cut to Latin letters and served by the page. All four are under the SIL Open Font License, which stands
beside them in `fonts/OFL.txt`. Three of them reserve their name, so their cut copies are called Prosopon Serif, Prosopon
Sans and Prosopon Marker.

### What each concept is

| Concept | Meaning | Already there? | Law | Wrong state unwritable? | What goes |
|---|---|---|---|---|---|
| `Ramp` | a path through one colour | no | at 0.30 it is the colour | it has one constructor | nine colours by day and eight by night, written by hand |
| `Scale` | a size and a ratio | no | steps compose | – | 3 type sizes, 6 spaces, 2 movement times written by hand |
| `Day`, `Night` | a ground that leaves room for ink | no | every role reads on it | a middle grey does not compile | the dark block written by hand |
| `Look` | the chosen things | as a stylesheet each application edits | `look` is total | its choices are closed, and `Sizes` and `Unit` take only the ranges that the laws are tried on | `--ink` … `--scrim` as things an application sets |
| `Title` | a name over one line: facts, "still trying", or a refusal | the recipe held its facts apart and joined them for the page | a mark changes only words | a line is one of three | the list's own facts line, the page's own refusal |
| `rows`, `numbered`, `section` | a run of parts, each in a row; a heading over a body | `Layout` is the run | one row for each part, in order, under its key | an item is a `div`, and only the list makes the row | four ways to draw a list, two ways to draw a heading |
| `Between`, `Group` | what parts two things of a run; whether a list stands on a ground | no | every choice gives every token | closed choices | the border and margins of an item |
| `Body::Writing` | a page whose main act sends its field | `Body` holds the act | one main act in a layer | `Body` has room for one | the CSS rule that knew a search by its input: a search and this field are one case, a label inside |

## 9. The order of the work

1. **Functions (done).** `crates/components/src/look.rs`: the ramp, the scale, `Day`, `Night`, `Look`, the laws, and two looks:
   `PLAIN` is b, the default, and `WARM` is a. The contract test writes `tokens.css` from `PLAIN`. The old names went in the
   same change, and `components.css` reads the new ones.
2. **The parts in roles**, group by group: button, page and sheet (done); item, list and facts (done); field, choice, chips and checkbox (done); the talk (done).
3. **Motion**: what answers, enters and leaves, with its frames.
4. **The recipe box** in look a and **the gallery** in the default look, each also in the dark.

No old token stays beside a new one: each step moves every use.
`docs/look/` holds the drawings until step 4, which deletes it: the applications then draw these screens.

## 10. Whose rules these are

The ramp through the colour at 30%, the 15° turn of hue, the walk along the ramp only as far as contrast asks, quiet tones in
proportion to their distance from white, the 1.2 scale, the dashed rule and the diamond are from
[typst-design](https://github.com/bmabsout/typst-design) (MIT, © 2026 Bassel El Mabsout). They are written again here in
Rust. Nothing depends on that repository.

The looks depart from it in three things. Notes on a tone need Lc 60 and not 75: they are short and stand beside words that
pass 75. The dashed rule has dashes 4 px long, where typst-design has round dots 6 pt apart. A look can take its titles in ink
and its colour as a marker, which typst-design does not have.
