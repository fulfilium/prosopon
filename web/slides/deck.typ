// The deck that presents Prosopon, one page a slide. The page typesets it in the browser; the presenter reads each
// page's notes from the `metadata` labelled `<notes>` that `notes` puts on it.

#set page(width: 32cm, height: 18cm, margin: (x: 2.8cm, y: 2.2cm), fill: rgb("#101418"))
#set text(font: "DejaVu Sans", size: 26pt, fill: rgb("#f2f4f6"))
#set align(horizon)
#set list(spacing: 0.9em)
#show heading: set text(size: 46pt)
#show heading: set block(below: 1em)
#show raw: set text(font: "DejaVu Sans Mono", size: 22pt)
#show raw.where(block: true): block.with(fill: rgb("#1d242c"), inset: (x: 0.9em, y: 0.7em), radius: 0.3em, width: 100%)

#let notes(words) = context [#metadata((page: here().page(), words: words)) <notes>]

#text(size: 80pt, weight: "bold")[Prosopon]

A page is a model, a step and a view.

#notes("This deck is a Prosopon page. Everything it does, the framework's host does for it.")

#pagebreak()

= What a page is

- A model: what the page knows
- A step: what a message does to it
- A view: what the model looks like

#notes("Three things and nothing else. No component state, no lifecycle.")

#pagebreak()

= The model

```rust
struct Model { at: At, view: View }

enum At {
    Opening(Number),
    Open { deck: Deck, place: Place },
}
```

This deck's whole state.

#notes("The deck is the count of these pages and their notes. The place carries its deck's last index, so it cannot name a page the deck lacks.")

#pagebreak()

= The step

```rust
fn update(&mut self, msg: Msg) -> Vec<Effect>
```

Pure: a message in, a new model and effects out.

#notes("Next, back, go to a number, show a view, and the typeset deck arriving. The tests run the step with no browser.")

#pagebreak()

= The view

A tree of elements and text, a function of the model alone.

- The painter keeps the previous tree
- Only the difference reaches the page

#notes("Press p to see the presenter's view: the same model, drawn another way.")

#pagebreak()

= Effects

A step never touches the world. It returns data.

```rust
Effect::Replace { href: "#6".into() }
```

This deck asks once for its pages, then only writes the slide into the address.

#notes("Reload the page, or send the link: the same slide opens.")

#pagebreak()

= The host

- Paints the view and runs the effects
- Listens to the sources the model names: here, the deck's place
- Typesets this deck: Typst, compiled in the page

#notes("A small TypeScript program. Each slide is a page of one Typst file, compiled once when the deck opens.")

#pagebreak()

= Try it

- Right, space, page down: next
- Left, page up: back
- p: the notes and the next slide
- ?: all that you can do here
- Tap the right half: next. The left half: back

#notes("That is the end of the deck. The previous slide is still a key away.")
