// The list of the open todos of one or several stores: one row each, in the order the page gives, with its price (low is
// urgent), the groups that name it, and what it waits on. The text of a row links to the page of its todo; where the
// list holds several stores, each row says which store it is of. The page's rows are the data `/data.json`: every text in them is a string value here, and no
// text of a store is read as markup.

// A page is compiled once and does not follow the system's theme, so it is the day's in both.
#import "/look.typ": light

#set page(width: 36em, height: auto, margin: (x: 1em, y: 1.2em), fill: light.ground)
#set text(font: "DejaVu Sans", size: 11pt, fill: light.ink)

#let rows = json("/data.json")
#let several = rows.map(row => row.store).dedup().len() > 1

// A wait: linked where the list holds the todo, and otherwise said as the old viewer says it.
#let wait(w) = if w.kind == "loaded" { link(w.href, w.label) } else if w.kind == "elsewhere" { w.label + ", in a store not loaded" } else { w.label + ", which its store does not hold" }

// Red at 0, through yellow, to green at 1: a scale, which the look has none of, and the number stands in it.
#let tint(price) = if price == none { light.note } else {
  gradient.linear(rgb("#c0392b"), rgb("#e6a817"), rgb("#2e8b57")).sample(price * 100%)
}

#if rows.len() == 0 [
  No open todos.
]

#for row in rows {
  grid(
    columns: (3em, 1fr),
    gutter: 0.8em,
    text(fill: tint(row.price), weight: "bold", if row.price == none { "–" } else { str(calc.round(row.price, digits: 2)) }),
    {
      link(row.href, row.text)
      if several {
        text(size: 0.8em, fill: light.note, "  " + row.store)
      }
      if row.groups.len() > 0 {
        linebreak()
        text(size: 0.8em, fill: light.note, "in " + row.groups.map(group => group.text).join(", "))
      }
      if row.waits.len() > 0 {
        linebreak()
        text(size: 0.8em, fill: light.note, [waits on #row.waits.map(wait).join([, ])])
      }
    },
  )
  v(0.5em)
}
