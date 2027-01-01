// The drawing of ../lines-and-desks.md, at one point to a CSS pixel. From this directory:
//   typst compile --ppi 144 drawings.typ 09.png
// The font is Inter. Colours and lengths are those of web/src/prosopon/tokens.css.
#let ground = rgb("#f2f3f5")
#let chosen = rgb("#c8d6f4")
#let ink = rgb("#1f2227")
#let rule = rgb("#cfd3d9")
#let edge = rgb("#74777d")
#let danger = rgb("#a7080f")
#let tap = 44pt
#let gap = 16pt

#set text(font: "Inter", size: 16pt, fill: ink)
#set par(leading: 0.55em)
#let at(x, y, body) = place(top + left, dx: x, dy: y, body)
#let window(w, h, body) = page(width: w, height: h, margin: 0pt, fill: ground, body)

// The line and its press area, four times their size.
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
