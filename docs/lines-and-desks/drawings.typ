// The drawings of ../lines-and-desks.md, one page each, at one point to a CSS pixel. From this directory:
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
#let danger = rgb("#a7080f")
#let tap = 44pt
#let gap = 16pt
#let bar = 56pt

#set text(font: "Inter", size: 16pt, fill: ink)
#set par(leading: 0.55em)

#let at(x, y, body) = place(top + left, dx: x, dy: y, body)
#let window(w, h, body) = page(width: w, height: h, margin: 0pt, fill: ground, body)
#let small(body, c: note) = text(size: 13.33pt, fill: c, body)

// A pane of `w` by `h` at (`x`, `y`): a title and what its page draws under it.
#let pane(x, y, w, h, title, body, close: none) = at(x, y, box(width: w, height: h, clip: true, inset: 16pt, {
  grid(columns: (1fr, auto), text(size: 19.2pt, weight: 700, title), if close != none { text(fill: act, size: 15pt, close) })
  v(4pt)
  body
}))

#let row(who, what, on: false) = block(width: 100%, inset: (x: 12pt, y: 10pt), radius: 12pt, below: 6pt,
  fill: if on { chosen } else { raised }, { text(weight: 600, who); linebreak(); small(what) })
#let para(n) = { for i in range(n) { block(below: 14pt, text(size: 16pt)[Ada writes a line about the example.test project, and then one more line about it.]) } }

#let inbox = { row("Ada", "The plan for Friday", on: true); row("Bo", "Two pictures of the hall"); row("Cleo", "Who brings the keys?"); row("Ada", "The list, again") }
#let thread(n) = { small[Ada, 9:12]; v(6pt); para(n) }
#let today = { row("9:30", "Ada: the plan"); row("11:00", "Hall, two pictures"); row("15:00", "Keys to Cleo") }
#let day(..on) = for h in range(9, 17) { block(width: 100%, height: 62pt, below: 0pt, stroke: (top: 1pt + rule), inset: (y: 6pt), grid(columns: (56pt, 1fr), small[#h:00],
  if h == 11 { block(width: 100%, height: 50pt, fill: chosen, radius: 12pt, inset: 10pt, text(weight: 600)[Hall, with Bo]) })) }

// A line at `x` (its middle), its handle, and what it looks like under a finger or a pointer.
#let line-at(x, y, h, taken: false) = {
  at(x - 0.5pt, y, rect(width: 1pt, height: h, fill: rule))
  at(x - 2pt, y + h / 2 - tap / 2, rect(width: 4pt, height: tap, fill: if taken { act } else { edge }))
}

// An application's button: in focus, on the desk beside it, or neither.
#let app(name, state) = box(height: tap, inset: (x: 16pt), radius: 12pt,
  fill: if state == "focus" { chosen }, stroke: if state == "shown" { 1.5pt + edge },
  align(horizon, text(fill: if state == "focus" { ink } else { act }, weight: if state == "focus" { 600 } else { 400 }, name)))

#let topbar(states, desks: none) = {
  at(0pt, 0pt, rect(width: 1440pt, height: bar, fill: raised, stroke: (bottom: 1pt + rule)))
  let desk(name, on) = box(height: bar, inset: (x: 14pt), stroke: (bottom: if on { 3pt + act } else { 0pt }),
    align(horizon, text(weight: if on { 700 } else { 400 }, fill: if on { ink } else { act }, name)))
  let cells = if desks == none { () } else { desks.map(((name, on)) => desk(name, on)) + (rect(width: 1pt, height: 28pt, fill: rule),) }
  at(16pt, 0pt, grid(columns: cells.len() + 4, rows: bar, align: horizon, column-gutter: 6pt,
    ..cells, ..("Mail", "Calendar", "Notes", "Today").zip(states).map(((name, state)) => app(name, state))))
  at(1440pt - 116pt, 6pt, app("Beside…", "none"))
}

#let phone(tab, crumbs, title, body, beside: none, close: none) = window(412pt, 732pt, {
  let top = if crumbs == none { 0pt } else { tap }
  if crumbs != none { at(0pt, 0pt, box(width: 412pt, height: tap, inset: (x: 16pt), align(horizon, crumbs))) }
  pane(0pt, top, 412pt, 732pt - top - bar, title, body, close: close)
  at(0pt, 732pt - bar, rect(width: 412pt, height: bar, fill: raised, stroke: (top: 1pt + rule)))
  at(0pt, 732pt - bar, grid(columns: (1fr,) * 4, rows: bar, align: center + horizon,
    ..("Mail", "Calendar", "Notes", "Today").map(n => app(n, if n == tab { "focus" } else if n == beside { "shown" } else { "none" }))))
})
#let link(t) = text(fill: act, t)

#let wide(states, desks: none, body) = window(1440pt, 640pt, { body; topbar(states, desks: desks) })
#let H = 640pt - bar

// 1 to 3: the phone.
#phone("Mail", [#link[Inbox] #h(12pt) *The plan*], [The plan for Friday], thread(6))
#phone("Calendar", none, [Thursday], day())
#phone("Mail", [#link[Inbox] #h(12pt) *The plan* #h(1fr) #link[Today]], [The plan for Friday], thread(6), beside: "Today", close: [Close Mail])

// 4 to 6: the window with one desk.
#wide(("focus", "none", "none", "none"), {
  pane(0pt, bar, 472pt, H, [Inbox], inbox)
  line-at(480pt, bar, H)
  pane(488pt, bar, 952pt, H, [The plan for Friday], thread(8))
})
#wide(("focus", "none", "none", "shown"), {
  pane(0pt, bar, 472pt, H, [Inbox], inbox)
  line-at(480pt, bar, H)
  pane(488pt, bar, 464pt, H, [The plan for Friday], thread(6), close: [Close Mail])
  line-at(960pt, bar, H)
  pane(968pt, bar, 472pt, H, [Today], today, close: [Close Today])
})
#wide(("none", "focus", "none", "shown"), {
  pane(0pt, bar, 952pt, H, [Thursday], day(), close: [Close Calendar])
  line-at(960pt, bar, H)
  pane(968pt, bar, 472pt, H, [Today], today, close: [Close Today])
})

// 7 and 8: the window with two desks.
#let two(a) = (("Morning", a), ("Writing", not a))
#wide(("focus", "none", "none", "shown"), desks: two(true), {
  pane(0pt, bar, 472pt, H, [Inbox], inbox)
  line-at(480pt, bar, H)
  pane(488pt, bar, 464pt, H, [The plan for Friday], thread(6), close: [Close Mail])
  line-at(960pt, bar, H)
  pane(968pt, bar, 472pt, H, [Today], today, close: [Close Today])
})
#wide(("none", "shown", "focus", "none"), desks: two(false), {
  pane(0pt, bar, 892pt, H, [A letter to the hall], para(9), close: [Close Notes])
  line-at(900pt, bar, H)
  pane(908pt, bar, 532pt, H, [Thursday], day(), close: [Close Calendar])
})

// 9 to 12: three panes, and the first line dragged. Every width is written in its pane.
#let D = 540pt
// Where a line stood or may come to stand, marked under the panes.
#let mark(x, c, body) = {
  at(x, D - 74pt, line(length: 74pt, angle: 90deg, stroke: (paint: c, dash: "dashed", thickness: 1.5pt)))
  at(x + 8pt, D - 24pt, small(body, c: c))
}
#let three(a, b, taken: false, extra: none, ..widths) = window(1440pt, D, {
  let w = widths.pos()
  extra
  let labelled(px, body) = { text(weight: 600, fill: act)[#px px]; v(4pt); body }
  pane(0pt, 0pt, a - gap / 2, D, [Inbox], labelled(w.at(0), inbox))
  line-at(a, 0pt, D, taken: taken)
  pane(a + gap / 2, 0pt, b - a - gap, D, [The plan], labelled(w.at(1), thread(5)))
  line-at(b, 0pt, D)
  pane(b + gap / 2, 0pt, 1440pt - b - gap / 2, D, [Today], labelled(w.at(2), today))
})
#three(480pt, 960pt, 472, 464, 472)
#three(640pt, 960pt, taken: true, 632, 304, 472, extra: {
  at(640pt - tap / 2, 0pt, rect(width: tap, height: D, fill: chosen))
  mark(480pt, note, [it stood here])
  mark(720pt, act, [the half: it settles within 8 px])
  at(640pt - 18pt, D / 2 + 18pt, circle(radius: 18pt, stroke: 2pt + act, fill: act.transparentize(80%)))
})
#three(720pt, 960pt, 712, 224, 472)
// The same drag as `tiles::arrange` draws it with the weights 2, 1 and 1.
#window(1440pt, D, {
  let (a, b) = (712pt, 1080pt)
  let labelled(px, c, body) = { text(weight: 600, fill: c)[#px px]; v(4pt); body }
  mark(963pt, danger, [it stood here])
  pane(0pt, 0pt, 704pt, D, [Inbox], labelled(704, act, inbox))
  line-at(a, 0pt, D)
  pane(720pt, 0pt, 352pt, D, [The plan], labelled(352, act, thread(5)))
  line-at(b, 0pt, D)
  pane(1088pt, 0pt, 352pt, D, [Today], labelled(352, danger, today))
})

// 13: the line and its press area, four times their size.
#window(900pt, 400pt, {
  let z(x) = x * 4
  let mid = 450pt
  at(mid - z(tap) / 2, 0pt, rect(width: z(tap), height: 400pt, fill: chosen))
  at(mid - z(1pt) / 2, 0pt, rect(width: z(1pt), height: 400pt, fill: rule))
  at(mid - z(4pt) / 2, 130pt, rect(width: z(4pt), height: z(tap), fill: edge))
  let measure(y, w, body) = {
    at(mid - w / 2, y, line(length: w, stroke: 1.5pt + ink))
    at(mid - w / 2, y - 5pt, line(length: 10pt, angle: 90deg, stroke: 1.5pt + ink))
    at(mid + w / 2, y - 5pt, line(length: 10pt, angle: 90deg, stroke: 1.5pt + ink))
    at(mid + z(tap) / 2 + 16pt, y - 10pt, box(width: 330pt, body))
  }
  measure(40pt, z(tap), [44: what a finger takes])
  measure(84pt, z(gap), [16: the gap between the panes])
  at(mid + z(tap) / 2 + 16pt, 200pt, box(width: 330pt)[4: the handle that is seen])
  at(mid + z(tap) / 2 + 16pt, 340pt, box(width: 330pt)[1: the line that is seen])
  for x in (mid - z(gap) / 2, mid + z(gap) / 2) { at(x, 0pt, line(length: 400pt, angle: 90deg, stroke: (paint: edge, dash: "dashed", thickness: 1pt))) }
  at(24pt, 340pt, box(width: mid - z(gap) / 2 - z(16pt) - 36pt, align(right)[here the text of the pane ends]))
  at(mid - z(gap) / 2 - z(16pt), 0pt, line(length: 400pt, angle: 90deg, stroke: (paint: danger, dash: "dotted", thickness: 1.5pt)))
})

// 14: the phone of picture 3, after a press on "Today" in the row of crumbs.
#phone("Today", [#link[The plan] #h(1fr) *Today*], [Today], today, beside: "Mail", close: [Close Today])
