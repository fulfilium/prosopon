# The look: a function from a few chosen things to every value the parts read

Status: built (§9). The functions and their laws are in `components::look`, every part is in roles, the recipe box
(`web/recipes`) stands in the warm look and the gallery (`web/gallery`) in the default one. The source field still has its own
boxes. §11 is what the look takes from the page its rules come from: its numbers have one owner (built), and the rest of it
is a design.

## 1. What a look means

```
Look  = ramp × what the ramp is for × day paper × night paper × voices
      × body × ratio × title step × unit × corners × marks × grouping
Theme = Light | Dark
look  : Look → Theme → Role → Value
```

A look is a handful of chosen things. Its meaning is a total function: for each theme it gives every role a value. A
part names a role and never a colour, a size or a distance. So two looks are two arguments to one function, and there is
one `components.css`.

The application picks the look, once, by the `tokens.css` that its page links, and the `look.typ` that its Typst
documents import. No part asks which look it is drawn in. Where two looks draw
different things (the marks between facts, the card round a group), the difference is a role with a value, and a value can
be "nothing".

The value of a role is **derived**, so nobody has to check it. These cannot come out: words that do not read on their
ground, a title smaller than its text, a gap inside a group wider than the gap between groups.

`crates/components/src/look.rs` is this function, and its tests hold the laws marked **tried** over random looks.

## 2. Two pieces, and everything else is made of them

**A ramp** is a path from dark to light through one colour: `Ramp : [0, 1] → Colour`. In OKLCH it is a straight line in
lightness and chroma, and the hue turns by 15° along it. `Ramp::through(colour)` is the one ramp whose value at 0.30 is
exactly that colour, and the value there is called the **strong** tone. A look is given a ramp. This is the maintainer's rule: colour comes from gradients, not from swatches.

**A scale** is a size and a ratio: `Scale { base, ratio }.at(n) = base · ratioⁿ`.

| Scale | base | ratio | positions |
|---|---|---|---|
| type | the body size | 1.2 (chosen) | note −1, body 0, item 0 to 1 (chosen), title 3 to 5 (chosen), a layer's title two steps under it |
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

Diamonds, and the rule of a look with coloured titles, stand at places on the ramp, which are typst-design's: a mark at
0.97, a rule at 0.90, a mark's edge at 0.80. By day each is as far from white as the ramp is there, whatever the paper is:
3, 10 and 20% for the maroon, and less for a lighter colour, whose ramp begins above black. By night they are 5, 16 and 32%
above the paper.

A tone that a screen cannot show has each channel cut off, as Typst does it, so one ramp is one set of colours in both.

| Role | What it is for | Where it comes from |
|---|---|---|
| `ground`, `raised`, `sheet` | the page, a thing on it (a card, a field), a layer over it | the paper, and small steps from it. By day a sheet is the paper itself, and the scrim parts it from the page |
| `fill` | a thing at rest that can be pressed; what the other person said | the paper's own hue, 0.06 away (0.08 dark) |
| `chosen` | what this person did: chose, ticked, said | the ramp, 0.09 away (0.13 dark) |
| `ink`, `note` | words; words beside them | the paper's hue, almost grey |
| `heading` | the name of a group. That of a page is `ink` | the strong tone by day and a light tone of the ramp by night, or `ink`: the look chooses |
| `act` | the words of anything that can be pressed | the ramp, or `ink` |
| `main`, `on-main` | the one main act | the strong tone, darker only as far as its words ask, then lighter until it stands 3:1 off its page |
| `main-held` | the main act under a finger | the same ramp, 0.07 darker |
| `rule` | a mark between things | the ramp or grey |
| `edge` | the edge of a control | grey in every look, so that a refusal alone is red |
| `danger` | a refusal, and a thing that failed | a red ramp of its own, and always with a sign beside it |
| `held` | a thing that held | a blue teal of its own (§12), and always with words or a sign beside it |
| `kind-1` … `kind-6` | what tells the lines of a chart and the parts of a drawing apart | six fixed hues, walked off the grounds (§12) |

`readable(ramp, start, need, grounds)` begins at the tone that the role would like and walks away from the grounds, 1% at a
time, until the words pass on **every** ground where that role may stand. A need is APCA (0.0.98G) and WCAG 2 together, and
the four needs are those of typst-design:

| Need | Lc | ratio | on the ground, a sheet, a raised thing | on `fill` and `chosen` |
|---|---|---|---|---|
| small | 90 | 7 | `ink` | |
| body | 75 | 7 | `note`, `heading`, `danger` | `ink` |
| subhead | 60 | 4.5 | `act` | `note`, `heading`, `danger`, `act`, `on-main` on `main` and `main-held` |
| headline | 45 | 3 | `edge` | `edge` |

**Law, tried.** For every colour, in both themes, every role of words passes its need on every ground where it may stand,
and `main` stands 3:1 off the ground, the sheet and a raised thing.

The law needs a paper that leaves room for ink. `Day::paper` takes a lightness of 0.955 or more and `Night::paper` one of
0.21 or less, both with a chroma of 0.02 or less. The looks are constants, so a middle grey does not compile. The law is tried over 4,096 random looks in
every test run, and a night of 0.22 fails.

## 4. Type

The size of a role is a position on the type scale. The gap between two lines is always half the body size, whatever the size
of the words: `line(n) = size(n) + ½ · body`. So large words stand closer in proportion, and no role chooses a leading.

A look has six voices: `title`, `heading`, `when` (a date or a time), `item` (the title of a thing in a list), `read` (what the
person came to read) and `control` (what they press). A voice is a family and a weight; the first three also have a tracking and
a case. A family
is what the device has, or a `Face` that the page serves: a file beside `tokens.css`, and the weights that it holds. A look
that is a `const` and asks a face for a weight its file lacks does not compile. A face that comes late waits for the next visit, so no words
move on an open page. Weight and colour part the roles before size does: an item's title is
heavier than body and at most one step above it, and a heading is no larger than body.

Laws, **tried**: sizes rise with their step; `line(n) / size(n)` falls as the step rises; `line(n) > size(n)`. Sizes are in `rem`, so a
person's own text size scales all of them.

## 5. Space

Four distances, each twice the one before: `near` 4 px (a title and its facts), `with` 8 px (the parts of one thing),
`apart` 16 px (one thing and the next), `section` 32 px (one group and the next).

**Laws.** Each distance is wider than the one before it (**tried**). The distance inside a group is smaller than the distance
around it: `section` holds a heading and one body and brings the small distance, and a column of sections takes the large
one, so a caller sets neither. A thing 44 px tall whose words are 20 px tall brings space of its own, so the parts measure from words and not
from boxes.

The page's words, its lists and its fields begin at one gutter (20 px), which `page` and the sheet have. Words inside a card, a field or a bubble begin at
that thing's own inset. A quiet act's words stand on the gutter; its box, which shows under a finger and as an edge where `--control-edge` asks for one, reaches past it.

The inset of a bubble is two of the distances: 8 px above and below its words, 16 px beside them. The bubbles of one person
stand the near distance apart, and two people the distance between things. The round of a bubble, 18 px, is the same in
every look, because it says "somebody said this" and not whose application it is. The box of a tick and its gap are two properties of the part, `--box` and `--beside` in the part's own sheet
(`--prosopon-box` and `--prosopon-beside` on a page), in `rem`, because they go with the words; a numbered step and a row that opens stand on the same two.

## 6. Depth and motion

Depth is a role with three values: at rest, raised, over the page. Tone says it, without a shadow. A sheet comes from the
foot of a phone, where the thumb is. On a wide screen it stands in the middle, no wider than 34 rem, and fades. The chosen part of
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

- **The quiet look is what you get when you say nothing.** `button(label, go)` is words in the act colour, with no box. A page
  that asks for an edge (`--control-edge`) asks it for the controls of one region, a field and a button alike.
- **Two main acts do not compile.** The filled look has no public function. The only way to write it is the act of a
  `Body`, and a `Body` has room for one: `Body::Acting(node, label, act)` on a page and in a sheet, and
  `Body::Writing(node, write)` for a field with its act at the foot (a talk). The act is a `Result`: what it does, or the reason why it
  cannot be done yet. A page inside a page would still compile. To refuse it,
  `page` would have to return a type other than `Node<A>`, and every place that puts a page into a tree would have to unwrap
  it. That costs more than it gives, so a law over the drawn tree checks it: at most one main act in each layer
  (`laws::one_main_act`).
- **The way back** is a quiet act with an arrow, and **More** is a quiet act at the other end of the same line.
- **A title stands over its facts**: `Title::new(words).when(time).facts(run)` takes the facts one by one, and the look draws the mark
  between them (a diamond in `WARM`, a dot in `PLAIN`). `item` and `page` both take a `Title`, so a thing has one head in its
  list and on its page, and a refusal stands in the same place in both.
- **A list draws its own edges**: `rows(parts)` and `numbered(parts)` give each part a row, and the look says whether a
  hairline or space parts two rows (`Marks`) and whether a list stands on a raised ground or on the page (`Group`).
  `section(heading, body)` sets a heading nearer to what it names than to what comes before. In a sheet that heading is a
  label. A look with capsules draws a row of them under the heading, and not under a label.
- **Tiles have two widths**, and a page gives no number: `tiles` for small things, `wide_tiles` for things that are read.
  [Pictures](wide-tiles/) at 390, 844 and 1280 points.
- **A long list shows its first rows**: `rows(parts).first(n, fold, flip)`. The line that says how many more there are
  stays under row `n`, open or shut.
- **Two halves**: `halves(parts)` is what a page is read by and what it leads to: a search and what it found, the ingredients
  and the method. On a phone they stand under one another, and from 56 rem beside one another, where a title with no way back
  stands on the first line of the list.
- **Chosen, ticked and said are one role**, so the words of a chip, a checkbox and an ingredient are ink and not links.
  The ground is `chosen`, and a second sign stands beside it for an eye that does not part the two tones: a check in a chip
  and a box, the edge of a control round a chosen option, an edge in the colour of the words round a box and a switch. The
  weight and the place of the words stay, so choosing moves nothing; only what is ticked off in a list goes to the note
  tone, because it is done with. While a press waits, the part dims.
- **A field** is a raised ground with an edge at 3:1, the same for every kind and in both looks. The label of a search
  stands inside it. What does not fit yet (`Said::Unfit`) is said once the person has left the field, in room that is kept
  while they type; what was refused (`Said::Refused`) is said at once. Both have a sign. An `entry` is a field with the
  button that takes it away. A card has no edge. Between two rows stands a hairline, or space.
- **A talk** is a sequence of messages: who, when, and what is said, in words or in parts of any kind. What stands over a
  message follows from the message before it: its time, where an hour or more lies between them, and who says it, there
  and where another person begins. So a message that comes changes no time and no name but its own and those of the one after it. What the person said stands at the end side on `chosen`, and what others said at the start side on `fill`;
  the first bubble of a person has one small corner at that side. A name stands over a run only when more than one other
  person writes, and a screen reader hears it always. How far the person's own words have got ("Not saved yet", "With them")
  stands once, under the last message it holds for. When it goes from one message to the next, the messages above close up by its
  line. That is an answer to what the person wrote, so it does not wait (`Program::sealed`).
  None of this reads what is said. Parts stand in the same bubble as words do, closer together than on a page. Its acts
  stand at its foot, inside it, because they are about what is said. A message that is still being written has the ring of a wait under its last
  line; the ring goes when it is whole, and what is there already can be read and pressed.
- **A talk keeps its end in sight.** A page with one talk opens at its end. While the end is in view, it is the place the
  reader holds: it stays where it is on the glass when a message comes, the keyboard opens or the text gets larger. It stays also while the last
  message grows, until the first line of that message is at the top. Steps that the reader opens stay where they are, and the end moves. A reader who
  has scrolled up holds what they read, and is told "1 new". What the person sends shows the end from anywhere in the talk,
  and with it the rows that waited, because the person has left the place these waited for.

### What the person sees

Send, a tick and Save take at once. "On its way" and "done" look the same on purpose: the person did it, and it is there.

| | Send in a talk | Save in the form | A tick |
|---|---|---|---|
| before | the words in the field, Send filled | the form, Save filled at its foot | an empty box, words in ink |
| cannot be done yet | the field is empty and Send is quiet; a screen reader says "Write a message first" | Save is quiet, with the reason under its name: "Give it a title first", "Time is a whole number of minutes"; once the person has left the time, its edge is red and the reason stands under it too | does not happen |
| just tapped (within 100 ms) | Send sinks a little and darkens | Save sinks a little and darkens | the row takes the fill tone |
| on its way | the bubble stands at the end of the talk, the field is empty | the sheet leaves, the recipe has its new facts | the box is ticked, the words go to the note tone |
| not saved after 10 s | "Not saved yet. Still trying." once, under the last message it holds for; the room under the last message is always kept | the same words where the facts stand; in a list they would change a row that nobody touched, so they wait behind "1 update" and "Show" | does not happen: a tick is this page's own, and a reload loses it |
| kept, no connection | "No connection. What you write is kept here." at the foot, over the field | a line at the foot of the page, in the words of the page: "Offline. Your changes go when the connection is back. Keep this page open until then." | does not happen |
| refused | a sign and the reason under the bubble ("Too many messages at once. Wait a minute."), and "Try again" | a sign and the reason where the facts stand ("Only the people of this box may change it."); Edit opens the form as the person left it | does not happen |
| done | as on its way; a program that knows more says it once, under the last message it holds for ("With them") | as on its way | as on its way |
| undone | not here: a message that was sent stays | Edit again | the same tap |

The offline line asks nothing of the reader, so it is as quiet as "Not saved yet": the note tone on the page's own ground.
Only a refusal is loud. A main act sinks and darkens under the finger. The way back is the quietest act of its page: words in the note tone, no fill, 44 px to the thumb.

The offline line stands at the foot of a page, which ends with room for it. A sheet covers it until the sheet leaves.
In a talk it stands on the field, so it never covers Send and never moves it.

### Orders of events

- **Two messages, one after the other.** They stand in the order in which they were tapped. "Not saved yet" is said once
  for all of them, under the last.
- **The first is refused and the second is not.** The refused one keeps its place, with its reason under it.
- **The answer was lost, and the person taps "Try again".** It sends the same message, so it can arrive once only. A message
  must carry an identity of its own from the first tap; in `talk` that is its key in the optic, "Try again" gives
  that key, and a law checks it.
- **A refusal comes while there is no connection.** Both show: the refusal is on its row and the offline line on the page.
- **A reload.** What was kept goes on its way. Refusals are gone, and with them the refused form: that is so today
  (`docs/components.md`, "refusals") and this work does not change it. Unsent text in a sheet is lost as well.
- **A second tab.** It shows what the store holds. "Not saved yet" and a refusal are seen where the person tapped.
- **Somebody else changes or deletes the recipe while the sheet is open.** The sheet stays as the person has it, and over
  the list where the recipe is gone. Save sends it, which puts a deleted recipe back, and the store decides; a refusal comes back as in the table.
- **A long list.** Add stands beside the title and scrolls away with it. A person who has scrolled goes back up to add.

### Two simplicities

Behaviour gets simpler. One thing on a screen has the strong fill, and it is the main act. One tone means "you did this". A
row that opens has an arrow. One thing gets longer for the person: Add in a scrolled list, as above.

Code gets simpler where the parts read: one `components.css` with roles, and no colour in it. It gets longer where
the values come from: the functions here replace a list of values written by hand. That is worth it, because an
application changes one colour and need not check a single pair.

## 8. The two looks

| | `WARM` | `PLAIN` |
|---|---|---|
| for | the maintainer's own applications | the library's default |
| colour | maroon, in the titles of sections, acts and marks | blue, in acts alone |
| paper | warm | cool, near white; groups on cards |
| type | Crimson Pro titles, a cut of Source Serif 4 for text, of Source Sans 3 for controls | the device's own typeface |
| type ratio | 1.2 | 1.2 |
| marks | capsules under a section's title, diamonds | hairlines between rows, dots |
| typefaces served | 83,960 bytes: 15,332, 49,856 and 18,772 | 0 |
| where | `web/looks/warm/` | `web/src/prosopon/tokens.css` |

The typefaces are cut to Latin letters and served by the page. All three are under the SIL Open Font License, which stands
beside them in `web/looks/warm/OFL.txt`. Two of them reserve their name, so their cut copies are called Prosopon Serif and
Prosopon Sans.

### What each concept is

| Concept | Meaning | Already there? | Law | Wrong state unwritable? | What goes |
|---|---|---|---|---|---|
| `Ramp` | a path from dark to light | no | `through` a colour, it is that colour at 0.30 | an application makes one through a colour, and only typst-design gives one by its two ends | nine colours by day and eight by night, written by hand |
| `Scale` | a size and a ratio | no | steps compose | – | 3 type sizes, 6 spaces, 2 movement times written by hand |
| `Day`, `Night` | a ground that leaves room for ink | no | every role reads on it | a middle grey does not compile | the dark block written by hand |
| `Look` | the chosen things | as a stylesheet each application edits | `look` is total | its choices are closed, and `Sizes` and `Unit` take only the ranges that the laws are tried on | `--ink` … `--scrim` as things an application sets |
| `Title` | a name, when it is, and one line: facts, "still trying", or a refusal | the recipe held its facts apart and joined them for the page | a mark changes only words | a line is one of three | the list's own facts line, the page's own refusal |
| `rows`, `numbered`, `section` | a run of parts, each in a row; a heading over a body | `Layout` is the run | one row for each part, in order, under its key | an item is a `div`, and only the list makes the row | four ways to draw a list, two ways to draw a heading |
| `Marks`, `Group` | the marks of a look, and with them where its rule stands (§11); whether a list stands on a ground | no | every choice gives every token | closed choices | the border and margins of an item |
| `Face`, `Family` | a typeface's file and the weights in it; what the device has, or a face | a family was text, and the file, its weights and its rule were written by hand | every file that a look's stylesheet names is beside it | in a `const` look a weight that the file lacks does not compile | `fonts.css` |
| `Said::Unfit` | words that do not fit yet, against words that were refused | only as Save's reason, far from the field | said and marked as a refusal is | a field says one of three | – |
| `entry` | one of several fields that can go | `field` beside a button, in the form | its one button is named by what it removes | it has both | the form's row with "Remove" in words |
| `wide_tiles` | a run of things that are read, side by side | `tiles` with another cell | one part alone is one cell; two or more share the line | two widths, not a number | a page's own grid |
| `Rows::first` | a list cut to a prefix, and a line for the rest | `rows` and `Disclosure`, which make two groups | the rows shown shut are a prefix of those shown open | the list is one value, cut once | a second list |
| `home` | the applications, a few of their things, and which of them are open | `choice` and `chips` light an option; `item` is one thing | each name is its own link, and one dot says "open" | the dot comes from the set of open pages alone | a bar drawn by hand |
| `halves` | a run of two parts, read by and led to | `column` is the run | those of a layout | – | – |
| `Body::Writing` | a page whose main act sends its field | `Body` holds the act | one main act in a layer | `Body` has room for one | the CSS rule that knew a search by its input: a search and this field are one case, a label inside |

## 9. The order of the work

1. **Functions (done).** `crates/components/src/look.rs`: the ramp, the scale, `Day`, `Night`, `Look`, the laws, and two looks:
   `PLAIN` is b, the default, and `WARM` is a. The contract test writes `tokens.css` from `PLAIN`. The old names went in the
   same change, and `components.css` reads the new ones.
2. **The parts in roles**, group by group: button, page and sheet (done); item, list and facts (done); field, choice, chips and checkbox (done); the talk (done).
3. **Motion (done)**: what answers, enters and leaves.
4. **The recipe box** in `WARM` and **the gallery** in `PLAIN`, each also in the dark and wide (done). Their pictures are in
   `web/e2e/recipes/` and `web/e2e/gallery/`, so the drawings of the first step are gone.

No old token stays beside a new one: each step moves every use.

## 10. Whose rules these are

The ramp through the colour at 30%, the 15° turn of hue, the walk along the ramp only as far as contrast asks, quiet tones in
proportion to their distance from white, the 1.2 scale, the rule of capsules and the diamond are from
[typst-design](https://github.com/bmabsout/typst-design) (MIT, © 2026 Bassel El Mabsout). The rules are written again here in
Rust, and their numbers are written by Typst from that repository (§11). No crate depends on it.

The looks depart from it in one thing. Notes on a tone need Lc 60 and not 75: they are short and stand beside words that
pass 75.

## 11. What the look learns from its original

Status: built. The pictures are
drawings: the pages as they were before step 2, with a stylesheet laid over them.

The rules of §10 were read from a Typst package. Its author has since set a web page with it,
[resume_typst](https://github.com/bmabsout/resume_typst) (branch `one-source`, `src/design/page.typ` and `page.css`),
and that page settles things that the package leaves open. Beside it `WARM` was paler where it should be firm, and busier
where it should be quiet.

### Drawn

In every picture the left of a pair is the page before step 2 and the right is the design. They were drawn with a tracking of 0.15 em in
section titles, not 0.14, and with a talk's times at step −½. They are not in the tree: the links lead to the
commit that had them.

The recipe box on a phone, by day and by night:

![The list and a recipe, 390 points, light][recipes-390-light]
![The list and a recipe, 390 points, dark][recipes-390-dark]

The gallery's rows, sections and talk in `WARM`, on a phone:

![The gallery in WARM, 390 points, light][gallery-390-light]
![The gallery in WARM, 390 points, dark][gallery-390-dark]

Wide: [a recipe][recipes-1280], [the same by night][recipes-1280-dark], [the
list][recipes-list-1280], [the gallery in `WARM`][gallery-1280], [the same by
night][gallery-1280-dark].

The gallery stands in `PLAIN`. [On a phone][gallery-plain-390] nothing in it changes, by day or by
night; [on a wide page][gallery-plain-1280] a date goes to the end of its title's line.

### What each rule is

A rule is a new value of a role, a new role, or a law on how two roles stand together. All of them fit one of the three.

| Rule of the page | There | `WARM` before step 2 | What it is | The design |
|---|---|---|---|---|
| a section's title | sans 600, capitals, 0.85 of body, tracking 0.15 em, the strong tone | 0.83, 0.12 em, a lighter tone | values of `heading` | tracking 0.14 em, which is typst-design's own number, and by day the strong tone. The size stays the scale's step −1 (0.83): 0.85 is no step, and the two differ by a third of a pixel |
| an entry's title | body's size, 700, ink | 1.10, 500 | values of `item` | step 0, 700 |
| what stands under it | hangs in by 12 px | no hang | a law on two roles, and one value, `hang` | 12 px, which is `near` and `with` together. `PLAIN` has 0 |
| when | serif, small capitals, old-style figures, 0.9 of body, tracking 0.02 em, muted, at the end of the title's line, never broken; under the title on a phone | a fact like the others | **a new role**: a sixth voice, `when` | serif 400, step −½ (0.91), tracking 0.02 em, all small capitals, the note's tone |
| the rule | capsules 8 px long, 4 px thick, 12 px from one to the next, under a section's title | square dashes 4 by 2, every 8 px, between any two rows | a value of the mark, and a law on where it stands | capsules, once, under a section's title |
| the diamond | may end a line, never starts one | does neither | the law holds already | the shape and the place stay. The tones change |
| the ramp is for section titles, links and stressed words | not for the page's title | the page's title is on it | the value of `title` | `ink`, in every look |

The page also puts on the ramp the one name that matters in a list of names, and stressed words. No part of ours says
either of them today, so there is no role to change and none is added.

### Where the design departs from the page

A part that a rule makes worse keeps what it has. Four rules were drawn as the page has them, and changed.

- **The capsules do not stand between rows.** [The first drawing][first-round] (left; its sans is a
  fallback, because the typeface came late) had them there, as the dashes were. Under a bar they read as a second
  bar, and in a list of short names they were louder than the names. On the page they stand under section titles alone,
  where they say "here begins". Between rows space is enough. The rule under a page's head goes too, because the first
  section draws its own. So a page that is one list has no rule. This is the largest change that a person sees. Without the
  rule, the text of a row that is open stood too near to the title of the next row, so it has 16 px under it where
  it had 8, in both looks.
- **On a phone, when is the first thing on the facts' line**, in its own voice. On the page it has a line of its own
  there. In a list that made every dated row one line taller and told nothing more.
- **The diamond never ends a line.** One at the end of a line was noise where each fact has its own line, and it made a
  long fact break.
- **The diamond keeps its corner.** At this size the page's rounder corner made it a circle.

A measured row keeps the `read` voice for its name. There the number and its bar lead, and a bold name fought them. Its
bar and the line of `steps` named `title` and would have turned to ink, so they take `heading`.

**The strong tone has to be let through.** `readable` takes chroma away from any tone that must read as body text, and a
section's title must. It would turn `#6a001a` into `#5a0020`. The strong tone reads on every paper as it is (Lc 92 on
the page, 77 on the darkest quiet tone under words), so it is shown whole, and the cap is kept for the tones that a walk
made. The needs in §3 stay. A look whose strong tone does not read is walked and capped as before.

Quiet tones by day are measured from white, so a mark can be a little lighter than a dim paper. Its edge parts it from
the paper then.

By night the page has no design to learn from. The words keep the tones that §3 walks to. The marks take typst-design's
quiet tones on a dark paper.

### Small capitals need glyphs

The served cut of Source Serif has neither small capitals nor old-style figures, and stops at weight 600. The page's own
font lacks them too, so its small capitals are capitals that the browser shrinks, thinner than the words beside them.
Source Serif itself has both. Every letter of a when is small, also the first of a month, so the word has one height.
The look says it with `font-variant-caps: all-small-caps`: the text stays as it was written, and a screen reader gets
that text. It needs the small capitals of capitals too (`c2sc`). Cut again with these three, up to 700, the file is
49,856 bytes where it was 33,888, and the typefaces of `WARM` come to 83,960 bytes from 67,992. In `PLAIN`, `when` is
the note's own voice, so no file is added.

### Who writes the numbers

The same rules were written twice, and the numbers had come apart:

| | typst-design | here, before step 2 |
|---|---|---|
| the strong tone | `#6a001a` | `#6b0021` |
| the pale end of the ramp | chroma 0.02, always | 0.02 at most |
| quiet tones by day | 3, 10 and 20% from white | 5, 12 and 20% from the paper |

The first line had two causes, and only one was a number.

- **Two ramps.** `Ramp::through` and typst-design's `ramp-from` are one function, except for a near grey (a chroma under
  0.006), to which ours gives a greyer light end, so that the ramp still goes through it. Ours was given a colour read off a
  picture, `oklch(0.335, 0.134, 14)`; theirs is the ramp itself: chroma 0.24 to 0.02, hue 5° to 20°.
- **Two ways back into sRGB.** The strong tone of that ramp, `oklch(0.30, 0.174, 9.5)`, is outside sRGB. Typst cuts each
  channel off and shows `#6a001a`. Our `shown` took chroma away and would show `#5b0020`. So one file of numbers did
  not make one colour. Ours now cuts off each channel as well, because that is the colour of the page. The other tones
  of the maroon ramp that both have are inside sRGB and come out equal.

**typst-design is the owner, and Typst says its numbers.** A small Typst file here,
`crates/components/looks/typst-design.typ`, imports typst-design at a pinned revision and gives the numbers that were
chosen there and the tones that come out of them:

| From typst-design | Its name there |
|---|---|
| the ramp: chroma 0.24 to 0.02, hue 5° to 20° | `ramps.maroon` |
| where the strong tone and the quiet tones stand: 30, 80, 90 and 97% | `stops` |
| the caps on chroma, 0.35 near the paper and 0.4 in small text | `quietness`, `legibility` |
| the four needs | `text-needs` |
| the ratio of the type scale, 1.2 | `ratio` |
| the turn of the hue and the pale end of a ramp through a colour, 15° and 0.02 | defaults of `ramp-from`. Typst cannot read a default, so the file makes such a ramp and measures it |
| the factor for quiet tones by night, 1.6 | in the body of `quiet-dark`, measured in the same way |
| the tracking of a section's title, 0.14 em | the default of `label-text`, to be measured from a label with it and without it |
| the tones that a ramp must show, by day and by night, for three of its ramps and two made by `ramp-from` | `shade`, `quiet`, `quiet-dark` |

The page tracks its section titles by 0.15 em. We take 0.14, and a change of it is made in typst-design, for paper and
page together.

`nix run .#typst-design` runs Typst on that file and writes `crates/components/src/typst_design.rs`, constants and a table of
tones, which is checked in as `tokens.css` is. `nix flake check` makes it again from the revision that `flake.nix` pins, and
compares the two. Nobody
copies a number by hand, nothing waits for another repository, and no crate depends on a Typst package or on Typst.
Typst writes the lines of Rust itself, so nothing is parsed. `WARM` stays a `const`, and a weight that a face lacks
still does not compile.

| | Which | Who has it |
|---|---|---|
| chosen there | the table above | typst-design |
| chosen there or on the page, without a name | the weights 600 and 700, the 0.02 em of a when, the capsule | a constant here, or in `components.css` for the capsule, which names beside it the rule that it follows |
| chosen here | the two papers, the typefaces, the body's size, the unit, the corners, `Group`, the diamond's shape, `hang` | a `Look` |
| derived | every tone, every size, every walk to a tone that reads | nobody. The table of tones is an answer to compare with, and no look reads it |

`Look` takes a ramp where it took a colour. `PLAIN` says `Ramp::through(blue)`, `WARM` says the ramp of typst-design. An application still picks a look with one argument.

### Types

```rust
// look.rs
pub struct Look { pub ramp: Ramp, pub heading: Lettered, pub when: Lettered, pub hang: Hang, pub marks: Marks, /* … */ }
pub enum Marks { CapsulesAndDiamonds, HairlinesAndDots }   // was Between
pub enum Case  { AsWritten, Capitals, SmallCapitals }      // one more
pub struct Lettered { /* voice, tracking, case */ }        // was Naming, which now also speaks for a when

// title.rs
pub enum Time { At(Moment), Words(String) }               // `viewtree` has a `When` already
Title::new("Pan lent to Grace").when(day).facts(["Kitchen", "Cast iron"])
```

`Marks` says which marks a look has, and the place follows from the mark: capsules stand under a section's title,
hairlines between two rows. A look with capsules between its rows cannot be written.

A title has at most one when, so it is not one fact among many. It belongs to the line under the title, with the facts:
a refusal or "still trying" takes the place of both, as it does today. A when is an instant or words, because "3–5 May"
and "since May" are whens too. It is no `Sentence`, because a `Sentence` can hold a link. A length of time, "15 min", is
a fact. "Due Friday" is a when. The caller says which, because the words cannot. An instant is set in the `when` voice in a talk,
on the board and among the facts. In a paragraph of the page's own words it keeps their type: `PLAIN` would set it small
and grey in the middle of a sentence.

**A talk sets its times one half step lower**, at the note's size (step −1). At step −½ a time was 205 points wide where
it is 164 today, and it led the words under it. At step −1 it is 187 points and stands back ([today, step −½ and step
−1][talk-390], each by day and by night).

Where it stands:

| Part | When | The hang |
|---|---|---|
| an item, in a list narrower than 32 rem | first on the facts' line | yes |
| an item, in a wider list, with a press or without | at the end of the title's line, before the press or the chevron | yes |
| a measured item | first on the facts' line at every width: the end of the title's line holds the number | yes |
| an item outside a list | first on the facts' line | yes |
| an item that `unfolds` | the first line under the title, at every width. `Unfolds` gets the same `when`, because it takes a `Disclosure` and no `Title` | yes |
| a page's head | first on the facts' line | no: a page is not an entry of anything |

It is drawn once. The line holds the when and a run of the other facts, and in a wide list both become cells of the
item's grid. The width is the list's own and not the window's, so every list becomes a container, as a measured one is
today. That can cost layout time, so step 3 measured a long list before and after, and gives both numbers in its
pull request. An item outside a list has no such width, and keeps the narrow form.

A when that fits its line is never broken. Words longer than the line break as other words do, because a time that is
cut off is worse than one that breaks. At the end of a title's line it takes half the row at most, and where a press
stands there too the title keeps two fifths.

"Not saved yet. Still trying." stands in place of the facts. A when at the end of the title's line stays, so the row keeps
its height; one on the facts' line makes room. A refusal takes the place of both.

The capsules stand under a section's title and not under a heading in a sheet: there the heading is the label of a
field, in the note's voice.

The gallery's examples "Due Friday" and "Since May" are whens. The pictures still show them as facts, apart from the
rows called "item: with a when", because the drawing changed styles and not words. Step 3 moved the examples, and its rows
are called "item: with a time".

### Each concept

| Concept | Meaning | Already there? | Law | Wrong state unwritable? | What goes |
|---|---|---|---|---|---|
| `when`, the voice | how a point in time is set | no: a date was a fact, and the talk had its own `.when` in the note's voice | reads as a note does, on every ground | a face without the weight does not compile | the talk's own rule; `Naming` as a name |
| `Time` | the one time that a thing has | `Moment`, for an instant; words had no type | at every width it is drawn once | one place, so never two; no link in it | the date as the first of the facts |
| `hang` | how far what is said of a thing stands in from its name | no | it is under `apart`, so it never reads as a level of a tree | two values, not a length | – |
| `Marks` | the marks of a look | `Between` | every choice gives every token | closed | `Between`, the six tokens of the rule and of the head, the rule under a page's head |
| the shared numbers | what typst-design chose | written twice | below | written by Typst, and compared by a check | `STRONG`, `TURN`, the colour `0.335, 0.134, 14`, three tones, the needs, which were literals here |

`Titles` says "coloured" or "ink" for the names of a page and of a group together. It keeps its name and speaks for
section titles alone. With the page's title in ink, the role `title` has the value of `ink` in both looks, so its token
went and the parts name `ink`.

### Laws

Those of §2 to §7 stay. New:

- For the same ramp from dark to white, every tone that both designs have is the same colour, `strong` first. A ramp
  through a colour darker than 0.30 ends before white, and there our marks by day are lighter than typst-design's, which
  would be mid-grey on a light paper. The test compares with the
  table of tones that the same command wrote.
- A tone inside sRGB is shown as it is, and one outside is the one that Typst shows. That holds for every ramp that a
  look can be given. Cutting a channel off can turn the hue: the strong tone of the maroon ramp turns towards red, and
  that is the colour of the page. In `PLAIN` the main act (lightness 0.52) turns by half a degree. A darker blue turns
  towards violet, by 6° at 0.45, which a held act has, and by 11° at 0.34, which no part of `PLAIN` shows.
- A rule begins and ends on a whole capsule, at every width: its mask repeats `round`, which fits a whole number of them.
  Looked at in the browser at every width from 320 to 1280 points, by hand.
- No line begins with a diamond, at every width from 320 to 1280 points. Tried in the browser.
- A when that fits its line never breaks, and is on the title's line or under it, never over it. Tried at the same
  widths.

### What the person sees

Nothing that is tapped, typed or waited for changes what it does or how it answers. A row that opens must stay 44 points
tall or more without the rule. In the gallery the shortest is 44 px tall at 320, 390 and 1280 px.

- A list is a column of bold names with space between them. The eye runs down the names, because what is said of each
  stands in from them. "The lemon tree moved to the balcony" takes one line of a phone where it took two.
- A section begins with a firm title and a row of capsules, once. A page's title no longer has the colour of an act, so
  the strong tone is left to sections, acts, bars and step numbers.
- A date can be told from the facts at a glance, and on a wide page the dates stand under one another at the end of the
  line.

### Two simplicities

What a person learns gets simpler: one mark for the start of a section, one voice for time, no colour on a page's title.
The author of a page has one more word to know, `when`.

The code gets longer. Seven tokens go (`--title`; `--head-rule`, `--head-gap`; `--rule-drawn`, `--rule-repeat`,
`--rule-height`, `--rule-past`) and two come for the rules (`--heading-rule`, `--row-rule`). The talk's own rule for a date goes too, and
the second copy of each number. In their place come the tokens of the `when` voice and of the hang, the type `Time`, the
item's second arrangement, and a Typst file with the command that runs it. The gain is not in length: a date is told
apart by its type, and a number is changed in one place.

### The order

1. This section, and its pictures (done).
2. **The numbers with one owner (done)**: the Typst file, the constants it gives, the check, the ramp as an argument, one way
   back into sRGB. The tones moved in this step and nothing else.
3. **When, the entry's title and its hang (done)**: the voice, `Title::when`, the new cut of the serif. The viewer's rows and
   the gallery's examples gave a date as a fact, and they moved. The talk and the board draw an instant by itself, and
   got the voice with it.
4. **The rule and the diamond (done)**: `Marks`, the capsules under a section's title, no rule between open rows.

Each of steps 2 to 4 is a pull request of its own. Each step moves every use and deletes the old value.

[first-round]: https://raw.githubusercontent.com/fulfilium/prosopon/a92e4df184595d526566cbddf9a6b99d3afcf17b/docs/look-from-page/first-round.png
[gallery-1280]: https://raw.githubusercontent.com/fulfilium/prosopon/a92e4df184595d526566cbddf9a6b99d3afcf17b/docs/look-from-page/gallery-1280.png
[gallery-1280-dark]: https://raw.githubusercontent.com/fulfilium/prosopon/a92e4df184595d526566cbddf9a6b99d3afcf17b/docs/look-from-page/gallery-1280-dark.png
[gallery-390-dark]: https://raw.githubusercontent.com/fulfilium/prosopon/a92e4df184595d526566cbddf9a6b99d3afcf17b/docs/look-from-page/gallery-390-dark.png
[gallery-390-light]: https://raw.githubusercontent.com/fulfilium/prosopon/a92e4df184595d526566cbddf9a6b99d3afcf17b/docs/look-from-page/gallery-390-light.png
[gallery-plain-1280]: https://raw.githubusercontent.com/fulfilium/prosopon/a92e4df184595d526566cbddf9a6b99d3afcf17b/docs/look-from-page/gallery-plain-1280.png
[gallery-plain-390]: https://raw.githubusercontent.com/fulfilium/prosopon/a92e4df184595d526566cbddf9a6b99d3afcf17b/docs/look-from-page/gallery-plain-390.png
[recipes-1280]: https://raw.githubusercontent.com/fulfilium/prosopon/a92e4df184595d526566cbddf9a6b99d3afcf17b/docs/look-from-page/recipes-1280.png
[recipes-1280-dark]: https://raw.githubusercontent.com/fulfilium/prosopon/a92e4df184595d526566cbddf9a6b99d3afcf17b/docs/look-from-page/recipes-1280-dark.png
[recipes-390-dark]: https://raw.githubusercontent.com/fulfilium/prosopon/a92e4df184595d526566cbddf9a6b99d3afcf17b/docs/look-from-page/recipes-390-dark.png
[recipes-390-light]: https://raw.githubusercontent.com/fulfilium/prosopon/a92e4df184595d526566cbddf9a6b99d3afcf17b/docs/look-from-page/recipes-390-light.png
[recipes-list-1280]: https://raw.githubusercontent.com/fulfilium/prosopon/a92e4df184595d526566cbddf9a6b99d3afcf17b/docs/look-from-page/recipes-list-1280.png
[talk-390]: https://raw.githubusercontent.com/fulfilium/prosopon/a92e4df184595d526566cbddf9a6b99d3afcf17b/docs/look-from-page/talk-390.png

## 12. Colours that tell things apart

A look had one colour for what can be pressed and none to tell things apart: the lines of a chart, the parts of a drawing,
a thing that held against one that failed. Each program wrote its own, once for day and once for night.

### What it means

```
kind : Look → Theme → Kind → Colour      Kind = 0 … 5
```

The colour of kind `n` is a tone of one hue, the hue of kind `n`, that stands off every ground on which it may lie, and as
much further as kind `n` asks:

```
kind(n) = tone(hue n, chroma n, l₀ + depth n · (far − l₀))
l₀      = the nearest lightness to the grounds of this look and theme that stands 3:1 off all of them
```

`far` is a dark grey's lightness by day (0.36) and near white's by night (0.93). Hue, chroma and depth are fixed, the same in both themes, so the blue
line is blue at night. The papers, and the tones that stand on them, give `l₀`: that is what a look already chooses.

**The hues do not follow the ramp.** Hues that turn with a look's hue bring two kinds together for some looks and some
eyes. So a look chooses nothing new, and it does not choose the kinds' hues, as it does not choose the hue of `danger`.

**There are six.** `Palette::kinds` is an array of six, so the seventh is `None` and a program must say what it does with it:
join the rest into one, draw them in small charts beside one another, or write each name on its line. A page has `--kind-1`
to `--kind-6` and no `--kind-7`, so none comes round again in silence.

**Held and failed.** Failed is `--danger`, because a refusal and a failed test both say that something is wrong and want
the same notice, and two names for one meaning drift apart. `--held` is a teal of its own, a tone for words as `danger`
is. Colour never carries either alone: both stand with words that say which it is. Where a program draws a sign, a held
thing has a check (✓) and a failed one the sign of a refusal. No law keeps a kind apart from `held` or `danger`, so a
chart does not use those two for lines.

### The laws, over random looks, by day and by night

- Each kind stands 3:1 off the ground, a sheet, a raised thing, `fill` and `chosen` (WCAG 2, 1.4.11).
- Any two kinds are 0.10 or more apart in OKLab (ΔE, the length of the difference), as a screen shows them, and as an eye
  with protanopia, deuteranopia or tritanopia sees them. The three simulations are the matrices of severity 1.0 of
  Machado, Oliveira and Fernandes, "A Physiologically-based Model for Simulation of Color Vision Deficiency", IEEE TVCG
  15(6), 2009, applied to linear sRGB.
- `held` reads as `danger` does, and the two are 0.10 or more apart in the same sense.

### One reading, several writers

`look::palette(look, theme)` is the one answer: a `Palette` of `Colour`s, `0xrrggbbaa`. `Palette::named` gives each with the
name of its role. `tokens_css` writes those as custom properties, `tokens_typ` as two Typst dictionaries (`light` and
`dark`) in `look.typ`, and a program with a window reads the fields. A scene in a page reads a name with `ink("--kind-1")`.

### Each question

| Question | Answer |
|---|---|
| Meaning | a function from the look, the theme and a number below six to a colour, and two more roles |
| Already there | the grounds, and the way `readable` walks a tone until it passes on all of them |
| Law | the three above |
| By construction | a seventh kind is not a value; the colours of a look and of its sheet cannot differ, because the sheet is written from them |
| What goes | the balancing pole's `--thought`, the literal colours of the source field's problems and of the viewer's failure and list, and in an application its copy of the look's values |
| Language | none: six numbers and one walk |
| Rule now said once | what a kind's colour is, which each program decided for itself |
| What an author writes | `var(--kind-2)`, `ink("--kind-2")`, `light.kind-2` or `palette(&PLAIN, Theme::Light).kinds.get(1)` |

### What the person sees

No new state and no new words. The balancing pole's thought, the source field's problems and the viewer's
failure have the colours of their page's look, by day and by night; the viewer's list is drawn once, in the day's. A
person tells the lines of a chart apart by their lightness as well as their hue, and reads their names where a program
writes them.

### Order of the work

The design, the roles with their laws, the reading in Rust and Typst, and then the pages that had colours of their own.

The source field's paper stays white by day and by night: it lies under a typeset document whose ink is black.

### Drawn

A chart with every kind, a held thing and a failed one, at 412 points: in `PLAIN` [by day](look/plain-light.png) and
[by night](look/plain-dark.png), and as an eye with deuteranopia sees them, [by day](look/plain-light-deuteranopia.png) and
[by night](look/plain-dark-deuteranopia.png); in `WARM` [by day](look/warm-light.png) and [by night](look/warm-dark.png).
Each line ends in its name. They are pictures of a page made for this change, which is not in the repository.
