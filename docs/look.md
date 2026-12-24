# The look: a function from a few chosen things to every value the parts read

Status: design, with drawings. No part has changed yet. §9 says what each step after this one builds.

## 1. What a look means

```
Look    = colour × paper × faces × body × ratio × unit × corner × marks
Theme   = Light | Dark
look    : Look → Theme → Role → Value
```

A look is a handful of chosen things. Its meaning is a total function: for each theme it gives every role a value. A
part names a role and never a colour, a size or a distance. So two looks are two arguments to one function, and there is
one `components.css`.

The value of a role is **derived**, so nobody can choose it wrongly: a colour that does not read, a heading smaller than
its text, a gap inside a group wider than the gap between groups. These are not rules for the author to remember. They
are laws of the function.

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

The roles are positions on these two. That is the whole library: a ramp, a scale, and three small tables.

### Laws of the two pieces

- `Ramp::through(c).at(0.30) = c`, for every colour `c`.
- Lightness never falls along a ramp, so contrast against a light ground never rises along it, and a search along it ends.
- `at(m + n) · base = at(m) · at(n)`: a step is the same step wherever it is taken.

## 3. Colour

A tone `d` away from the paper is the ramp at the lightness `paper ∓ d`, with its chroma held under `0.35 · distance from
white`; on a dark paper the distance is `1.6 · d` and is measured from that paper. Light and dark read the same ramp.

| Role | What it is for | Where it comes from |
|---|---|---|
| `ground`, `raised`, `sheet` | the page, a thing on it (a card, a field), a layer over it | the paper, and small steps from it |
| `fill` | a thing at rest that can be pressed; what the other person said | the paper's own hue, 0.06 away (0.08 dark) |
| `chosen`, `on-chosen` | what this person did: chose, ticked, said | the ramp, 0.09 away (0.13 dark) |
| `ink`, `note` | words; words beside them | the paper's hue, almost grey |
| `title`, `heading` | the names of a page and of a group | the ramp, or `ink`: the look chooses |
| `act` | the words of anything that can be pressed | the ramp, or `ink` |
| `main`, `on-main` | the one main act | the chosen colour, darker only as far as its words ask |
| `rule`, `edge` | a mark between things; the edge of a control | the ramp or grey |
| `danger` | a refusal | a red ramp of its own, and always with a sign beside it |

`readable(ramp, start, need, grounds)` begins at the tone that the role would like and walks away from the grounds, 1% at a
time, until the words pass on **every** ground where that role may stand. The needs are APCA (0.0.98G) and WCAG 2 together:

| Need | Lc | ratio | roles |
|---|---|---|---|
| read | 75 | 7 | `ink`, `on-chosen` |
| note, large | 60 | 4.5 | `note`, `act`, `title`, `heading`, `on-main`, `danger` |
| edge | 45 | 3 | `edge` |

**Law.** For every colour, in both themes, every role of words passes its need on every ground where it may stand.
`docs/look/look.rs` tries it on 4,000 random colours in the three looks and both themes (24,000 palettes) before it writes a
file. The law needs a paper that leaves room for ink, so a paper is parsed: `Paper::light(l, c, h)` and `Paper::dark(l, c, h)`
refuse a middle grey, and `look` then has no failure to report.

## 4. Type

The size of a role is a position on the type scale. The room between two lines grows by half as much as the words do:
`line(n) = size(n) + ½ · body`. So large words stand closer than small ones, and no role chooses a leading.

A look has four voices: `title`, `heading`, `read` (what the person came to read) and `control` (what they press). A voice is
a family, a weight, a width, a tracking and a case. Weight and colour part the roles before size does: an item's title is half
a step above body and heavier, and a heading is no larger than body.

Laws: sizes rise with their step; `line(n) / size(n)` falls as the step rises; `line(n) > size(n)`. Sizes are in `rem`, so a
person's own text size scales all of them.

## 5. Space

Four distances, each twice the one before: `near` 4 px (a title and its facts), `with` 8 px (the parts of one thing),
`apart` 16 px (one thing and the next), `section` 32 px (one group and the next).

**Law.** The distance inside a group is smaller than the distance around it. A part cannot break it, because a layout takes
the level of its children and gives its own gap as the level above. A thing 44 px tall whose words are 20 px tall brings
space of its own, so the parts measure from words and not from boxes.

Every left edge is the gutter (20 px). A quiet act has no box, so its words stand on the gutter and its target reaches past.

## 6. Depth and motion

Depth is a role with three values: at rest, raised, over the page. Tone says it, without a shadow. A corner inside another
is the outer corner less the distance between them, so the two are concentric.

| Role | Time | Curve | Under reduced motion |
|---|---|---|---|
| answers a press | at once, and 120 ms for a switch | none: the finger is already there | the tone changes, nothing shrinks |
| enters | 270 ms | fast, then slow | it is there |
| leaves | 180 ms | slow, then fast | it is gone |

Laws: leaving is shorter than entering; every movement is 0 under reduced motion; nothing that enters moves what the finger
is on. The time that a notice stays (5 s) is a dwell and not a movement, and reduced motion leaves it alone, as today.

The drawings are still, so they show a press but not a sheet that enters. The motion step shows that as a strip of frames.

## 7. The parts name roles

- **The quiet look is what you get when you say nothing.** `button(label, go)` becomes words in the act colour, with no box.
  `Tone::Plain` goes.
- **Two main acts do not compile.** The filled look loses its public function. The only way to write it is the act of a
  `Body`, and a `Body` has room for one: `Body::Acting(node, label, go)` on a page, the same in a sheet, and a new arm
  `Body::Writing` for a field with its act at the foot (a talk). A page inside a page would still compile. To refuse it,
  `page` would have to return a type other than `Node<A>`, and every place that puts a page into a tree would have to unwrap
  it. That costs more than it gives, so a law over the drawn tree checks it: at most one main act in each layer.
- **The way back** is a quiet act with an arrow, and **More** is a quiet act at the other end of the same line.
- **Facts are a run**: `item(title, facts)` takes the facts one by one, and the look draws the mark between them (a diamond
  in a, a dot in b and c). Today the caller types the dot into the text.
- **Chosen, ticked and said are one role**, so the words of a chip, a checkbox and an ingredient are ink and not links.
- **A field** is a raised ground with an edge at 3:1. A card has no edge. Between two rows stands one rule, or space.
- **New parts**: `heading`, and a talk (bubbles in runs by one person, a time between runs, the field at the foot).

### What the person sees

Send, a tick and Save take at once. "On its way" and "done" look the same on purpose: the person did it, and it is there.

| | Send in a talk | Save in the form | A tick |
|---|---|---|---|
| before | the words in the field, Send filled | the form, Save filled at its foot | an empty box, words in ink |
| just tapped (within 100 ms) | Send sinks a little and lightens | Save sinks a little and lightens | the row takes the fill tone |
| on its way | the bubble stands at the end of the talk, the field is empty, Send is quiet | the sheet leaves, the recipe has its new facts | the box is ticked, the words go to the note tone |
| not saved after 10 s | "Not saved yet. Still trying." under the bubble | the same words where the facts stand | the same words, once, at the foot |
| kept, no connection | the line at the foot: "Offline. Your changes are kept on this device and go when the connection is back." | the same line | the same line |
| refused | a sign and the reason under the bubble ("Too many messages at once. Wait a minute."), and "Try again" | a sign and the reason where the facts stand ("Only the people of this box may change it."); Edit opens the form as the person left it | the box is as it was, with the reason under it |
| the form does not fit | Send stays quiet while the field is empty | the sheet stays; a sign and "Time is a whole number of minutes" under that field | does not happen |
| done | as on its way | as on its way | as on its way |
| undone | not here: a message that was sent stays | Edit again | the same tap |

### Two simplicities

Behaviour gets simpler. One thing on a screen is filled, and it is the main act. One tone means "you did this". A row that
opens has an arrow, and a word in the act colour can be pressed. Nothing gets more complicated for the person.

Code gets simpler where the parts read: one `components.css` with roles, and no size or colour in it. It gets longer where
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
| `Ramp` | a path through one colour | no | at 0.30 it is the colour | it has one constructor | nine colours written by hand, twice |
| `Scale` | a size and a ratio | no | steps compose | – | 3 type sizes, 6 spaces, 2 movement times written by hand |
| `Paper` | a ground that leaves room for ink | no | every role reads on it | a middle grey does not parse | the dark block written by hand |
| `Look` | the chosen things | as a stylesheet each application edits | `look` is total | every field is a closed choice | `--ink` … `--scrim` as things an application sets |
| `Body::Writing` | a page whose main act sends its field | `Body` holds the act | one main act in a layer | `Body` has room for one | nothing: a talk has no part today |

## 9. The order of the work

1. **Functions.** `crates/components/src/look.rs`: the ramp, the scale, `Paper`, `Look`, the laws, and the two looks that
   were chosen. The contract test writes `tokens.css` from the default look, as it writes the motion block today. The old
   names go in the same change, and `components.css` reads the new ones.
2. **The parts in roles**, group by group: button, page and sheet; item, list and facts; field, choice and checkbox; the talk.
3. **Motion**: what answers, enters and leaves, with its frames.
4. **The recipe box** in look a and **the gallery** in the default look, each also in the dark.

No old token stays beside a new one: each step moves every use.

## 10. Whose rules these are

The ramp through the colour at 30%, the 15° turn of hue, the walk along the ramp only as far as contrast asks, quiet tones in
proportion to their distance from white, the 1.2 scale, the dashed rule and the diamond are from
[typst-design](https://github.com/bmabsout/typst-design) (MIT, © 2026 Bassel El Mabsout). They are written again here in
Rust. Nothing depends on that repository.
