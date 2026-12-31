// The drawings of ../windows.md, one page each, at one point to a CSS pixel. From this directory:
//   typst compile --ppi 144 drawings.typ '{0p}.png'
// The font is Inter. Colours and lengths are those of web/src/prosopon/tokens.css.

#let ground = rgb("#f2f3f5")
#let raised = rgb("#ffffff")
#let fill = rgb("#dde0e5")
#let chosen = rgb("#c8d6f4")
#let ink = rgb("#1f2227")
#let note = rgb("#4d5055")
#let act = rgb("#004ac7")
#let rule = rgb("#cfd3d9")
#let edge = rgb("#74777d")
#let tap = 44pt
#let gap = 8pt
#let grip = 18pt

#set text(font: "Inter", size: 16pt, fill: ink)
#set par(leading: 0.55em)

#let at(x, y, body) = place(top + left, dx: x, dy: y, body)
#let small(body, c: note) = text(size: 14pt, fill: c, body)
#let dot = box(baseline: -3pt, circle(radius: 3pt, fill: edge))

// ---- what the pages show, as in the trial ----
#let item(name, when, on: false, away: false) = block(width: 100%, inset: (x: 12pt, y: 8pt), radius: 8pt, below: 2pt,
  fill: if on { chosen }, stroke: if away { 1pt + edge }, { name; if away { small[ ↗] }; linebreak(); small(when) })
#let todos(on: none, away: none, when: "Friday") = for (i, (n, w)) in (("Book the ferry to the island", when), ("Return the borrowed telescope", "Saturday"),
  ("Choose a colour for the shed door", "No date"), ("Send the choir the new song list", "Monday"), ("Repair the garden lamp", "Next week"),
  ("Ask about the atlas of tides", "Next week"), ("Clean the kettle", "No date")).enumerate() { item(n, w, on: i == on, away: i == away) }
#let title(t) = block(below: 10pt, text(size: 23pt, weight: 700, t))
#let mention(t, behind) = block(above: 18pt, { text(fill: act, weight: 600, underline(t)); text(fill: note)[ ↗]; linebreak(); small(behind) })
#let ferry(when: "Friday", said: false) = {
  title[Book the ferry to the island]; small(when); parbreak()
  [The morning boat fills up first. The harbour office wrote with the winter times.]
  mention([The letter it came from], [Harbour Office: Winter ferry times])
  if said { mention([What you said about it], [Done. It is on next week now.]) }
}
#let letter = {
  title[Winter ferry times]; small[Harbour Office]; parbreak()
  [Dear passengers, from January the first boat leaves at 07:40 and the last one returns at 18:15. Bicycles travel free on weekdays.]
  mention([The todo it became], [Book the ferry to the island, Friday])
  mention([Where it is in your calendar], [Friday 8, 07:40])
}
#let bubble(body, mine: false) = align(if mine { right } else { left }, block(below: 10pt, inset: (x: 14pt, y: 10pt), radius: 14pt, fill: if mine { chosen } else { fill }, body))
#let talk = {
  title[About: Book the ferry]
  mention([Book the ferry to the island], [Next week])
  v(8pt)
  bubble[I have read this. What would you like to do?]
  bubble(mine: true)[Move it to next week]
  bubble[Done. It is on next week now.]
}

// ---- a window: the names over it, and what stands under them ----
// `names` are the chain: (name, how), where how is "at" (in focus), "in" (drawn too), "open" (in the window, not drawn) or "up" (above it).
#let names(x, y, w, chain, on: true, close: true) = at(x, y, box(width: w, height: tap, clip: true,
  fill: if on { raised } else { ground }, stroke: (top: if on { 2pt + act } else { 0pt }, bottom: 1pt + rule), {
    let cell(n, how) = box(height: tap, inset: (x: 10pt), stroke: (bottom: if how == "at" and on { 3pt + act } else if how == "at" or how == "in" { 3pt + edge }),
      align(horizon, text(size: 15pt, weight: if how == "at" and on { 600 } else { 400 }, fill: if how == "at" and on { act } else if how == "up" { edge } else { ink }, n)))
    at(6pt, 0pt, grid(columns: chain.len() * 2 - 1, rows: tap, align: horizon,
      ..chain.map(((n, how)) => cell(n, how)).intersperse(text(fill: edge)[›])))
    if close { at(w - tap, 0pt, box(width: tap, height: tap, align(center + horizon, text(size: 18pt, fill: note)[×]))) }
  }))
#let view(x, y, w, h, body, low: false) = at(x, y, box(width: w, height: h, clip: true, fill: if low { fill.lighten(45%) } else { raised }, inset: (x: 18pt, y: 16pt), body))
#let list(x, y, w, h, body) = at(x, y, box(width: w, height: h, clip: true, fill: ground, inset: (x: 8pt, y: 8pt), body))
#let handle(x, y, down, c: edge) = at(x - if down { 22pt } else { 2pt }, y - if down { 2pt } else { 22pt }, rect(width: if down { 44pt } else { 4pt }, height: if down { 4pt } else { 44pt }, radius: 2pt, fill: c))
// A line at its end: what waits behind it is one pull away.
#let waits(x, y, w) = { at(x, y, rect(width: w, height: grip, fill: fill)); handle(x + w / 2, y + grip / 2, true) }

// ---- the line of actions, and Home in its two rectangles ----
#let verb(t, key: none) = box(inset: (x: 9pt), { text(size: 15pt, weight: 600, fill: act, t); if key != none { small[ #key] } })
#let acts(y, w, left, right) = at(0pt, y, box(width: w, height: tap, fill: raised, stroke: (top: 1pt + rule), inset: (x: 6pt),
  align(horizon, grid(columns: (auto, 1fr, auto), left, [], right))))
#let apps = ("Todos", "Inbox", "Mail", "Calendar", "Secretary")
#let bar(y, open, sheet: false) = at(0pt, y, box(width: 412pt, height: 54pt, fill: fill, grid(columns: (48pt,) + (1fr,) * 5, rows: 54pt, align: center + horizon,
  text(size: 20pt, fill: if sheet { act } else { note })[⌂],
  ..apps.map(a => { if a in open { at(0pt, 6pt, box(width: 72.8pt, align(center, circle(radius: 3pt, fill: edge)))) }; text(size: 14pt, fill: note, a) }))))
#let few = (Todos: ("7", ("Book the ferry to the island", "Return the borrowed telescope", "Choose a colour for the shed door")), Inbox: ("3", ("The club wants the telescope by noon", "Shall I put the ferry on Friday?", "The library holds a book for a week")),
  Mail: ("8", ("Winter ferry times", "The telescope", "Songs for spring")), Calendar: ("7", ("Thursday 7", "Friday 8", "Saturday 9")), Secretary: ("3", ("This morning", "About: Songs for spring", "About: Book the ferry")))
#let home(wd, ht, open, things, n: 3) = box(width: wd, height: ht, fill: fill, inset: (x: 14pt, y: 12pt), clip: true, {
  for a in apps {
    let (count, xs) = few.at(a)
    block(below: 6pt, grid(columns: (1fr, auto), { text(weight: 600, a); if a in open { h(8pt); dot } }, small(count)))
    for x in xs.slice(0, n) { block(below: 0pt, inset: (y: 5pt), width: 100%, grid(columns: (1fr, auto), box(width: 100%, height: 17pt, clip: true, box(width: 600pt, small(c: if x in things { ink } else { note }, if wd < 300pt and x.len() > 24 { x.slice(0, 22).trim() + "…" } else { x }))), if x in things { dot })) }
    v(12pt)
  }
  text(weight: 600)[Settings]; if "Settings" in open { h(8pt); dot }
})

#let phone(open, left, right, body, sheet: false) = page(width: 412pt, height: 760pt, margin: 0pt, fill: ground, {
  body
  if not sheet { acts(760pt - 54pt - tap, 412pt, left, right) }
  bar(760pt - 54pt, open, sheet: sheet)
})
#let P = 760pt - 54pt - tap
#let wide(open, things, left, right, body) = page(width: 1440pt, height: 760pt, margin: 0pt, fill: fill, {
  at(0pt, 0pt, home(212pt, 760pt - tap, open, things))
  at(212pt, 0pt, box(width: 1228pt, height: 760pt - tap, body))
  acts(760pt - tap, 1440pt, left, right)
})
#let H = 760pt - tap
#let step(n, of) = { verb[↑]; small[#n of #of]; verb[↓] }
#let half = 610pt

// 1: a todo on the phone. Its list waits behind the edge of the same window.
#phone(("Todos",), { verb[‹ Todos]; verb[↑]; verb[↓] }, { verb[Done]; verb[Ask]; verb[Take out] }, {
  names(0pt, 0pt, 412pt, (("Todos", "open"), ("Book the ferry to the island", "at")), close: false)
  waits(0pt, tap, 412pt)
  view(0pt, tap + grip, 412pt, P - tap - grip, ferry())
})
// 2: the letter was pressed in it.
#phone(("Todos", "Mail"), { verb[‹ Book the ferry…]; step(1, 8) }, verb[Ask], {
  names(0pt, 0pt, 412pt, (("Mail", "up"), ("Winter ferry times", "at")))
  waits(0pt, tap, 412pt)
  view(0pt, tap + grip, 412pt, P - tap - grip, letter)
})
// 3: the line was pulled down.
#let m = 330pt
#phone(("Todos", "Mail"), { verb[‹ Book the ferry…]; step(1, 8) }, verb[Ask], {
  names(0pt, 0pt, 412pt, (("Todos", "open"), ("Book the ferry to the island", "at")), on: false)
  view(0pt, tap, 412pt, m - tap, ferry(), low: true)
  at(0pt, m, rect(width: 412pt, height: gap, fill: fill)); handle(206pt, m + gap / 2, true)
  names(0pt, m + gap, 412pt, (("Mail", "up"), ("Winter ferry times", "at")))
  view(0pt, m + gap + tap, 412pt, P - m - gap - tap, letter)
})
// 4: Home on the phone.
#phone(("Todos", "Mail"), none, none, sheet: true, at(0pt, 0pt, home(412pt, 706pt, ("Todos", "Mail"), ("Book the ferry to the island", "Winter ferry times"))))

// 5: one window.
#wide(("Todos",), ("Book the ferry to the island",), { verb([‹ Todos], key: "←"); step(1, 7) }, { small[Book the ferry to the island]; verb([Done], key: "d"); verb([Ask], key: "a"); verb([Take out], key: "o"); verb([Fill], key: "z") }, {
  names(0pt, 0pt, 1228pt, (("Todos", "in"), ("Book the ferry to the island", "at")), close: false)
  list(0pt, tap, 440pt, H - tap, todos(on: 0))
  view(441pt, tap, 787pt, H - tap, ferry()); handle(440pt, H / 2, false)
})
// 6: the letter was pressed: it takes half.
#let left(on, when: "Friday", ..n) = { names(0pt, 0pt, half, (("Todos", "in"), ("Book the ferry to the island", if on { "at" } else { "in" })), on: on)
  list(0pt, tap, half, 270pt, todos(on: 0, when: when)); view(0pt, tap + 271pt, half, H - tap - 271pt, ferry(when: when, ..n)); handle(half / 2, tap + 270pt, true) }
#wide(("Todos", "Mail"), ("Book the ferry to the island", "Winter ferry times"), { verb([‹ Book the ferry…], key: "←"); step(1, 8) }, { small[Winter ferry times]; verb([Ask], key: "a") }, {
  left(false); handle(half + 4pt, H / 2, false)
  names(half + gap, 0pt, half, (("Mail", "up"), ("Winter ferry times", "at")))
  view(half + gap, tap, half, H - tap, letter)
})
// 7: the todo has the focus and Ask is pressed. The talk covers the letter, which was left longest ago.
#wide(("Todos", "Mail", "Secretary"), ("Book the ferry to the island", "Winter ferry times", "About: Book the ferry"), { verb([‹ Book the ferry…], key: "←"); step(3, 3) }, none, {
  left(false, when: "Next week", said: true); handle(half + 4pt, H / 2, false)
  names(half + gap, 0pt, half, (("Secretary", "up"), ("About: Book the ferry to the island", "at")))
  waits(half + gap, tap, half)
  view(half + gap, tap + grip, half, H - tap - grip, talk)
})
// 8: from 5, Take out was pressed.
#wide(("Todos",), ("Book the ferry to the island",), { verb([‹ Todos], key: "←"); step(1, 7) }, { small[Book the ferry to the island]; verb([Done], key: "d"); verb([Ask], key: "a") }, {
  names(0pt, 0pt, half, (("Todos", "at"),), on: false)
  list(0pt, tap, half, H - tap, todos(away: 0)); handle(half + 4pt, H / 2, false)
  names(half + gap, 0pt, half, (("Todos", "up"), ("Book the ferry to the island", "at")))
  view(half + gap, tap, half, H - tap, ferry())
})
// 9: one drag of the upright line to the left, with the axis taken from each rectangle, and from the rectangle with every line in the middle.
#page(width: 1240pt, height: 270pt, margin: 0pt, fill: ground, {
  let desk(x, name, ..ws) = { at(x, 14pt, small(name)); for (l, t, w, h, n) in ws.pos() { at(x + l * 1pt, 44pt + t * 1pt, box(width: w * 1pt, height: h * 1pt, fill: raised, stroke: 1pt + rule, align(center + horizon, n))) } }
  desk(20pt, [Before], (0, 0, 180, 212, "Todos"), (184, 0, 180, 104, "Mail"), (184, 108, 180, 104, "Calendar"))
  desk(438pt, [After, each rectangle decides: the pair turns], (0, 0, 109, 212, "Todos"), (113, 0, 124, 212, "Mail"), (241, 0, 124, 212, "Calendar"))
  desk(856pt, [After, as proposed: one line moved], (0, 0, 109, 212, "Todos"), (113, 0, 251, 104, "Mail"), (113, 108, 251, 104, "Calendar"))
})
