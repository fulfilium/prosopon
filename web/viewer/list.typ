// The list of a store's open todos: one row each, in the order the page gives, with its price (low is urgent) and the
// groups that name it. The text of a row links to the page of its todo. The page's rows are the data `/data.json`: every text in them is a string value here, and no
// text of a store is read as markup.

#set page(width: 36em, height: auto, margin: (x: 1em, y: 1.2em), fill: white)
#set text(font: "DejaVu Sans", size: 11pt, fill: rgb("#1c2126"))

#let rows = json("/data.json")

// Red at 0, through yellow, to green at 1.
#let tint(price) = if price == none { luma(150) } else {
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
      if row.groups.len() > 0 {
        linebreak()
        text(size: 0.8em, fill: luma(110), "in " + row.groups.map(group => group.text).join(", "))
      }
    },
  )
  v(0.5em)
}
