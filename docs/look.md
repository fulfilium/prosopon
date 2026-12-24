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
| type | the body size | 1.2 (chosen) | note −1, body 0, heading 1, title 4 |
| space | one unit, 4 px | 2 | near 0, with 1, apart 2, section 3 |
| time | one beat, 120 ms | 1.5 | answer 0, leave 1, enter 2 |

The roles are positions on these two. That is the whole library: a ramp, a scale, and three small tables.

### Laws of the two pieces

- `Ramp::through(c).at(0.30) = c`, for every colour `c`.
- Lightness rises along a ramp, so contrast against a light ground falls along it, and a search along it ends.
- `at(m + n) · base = at(m) · at(n)`: a step is the same step wherever it is taken.

