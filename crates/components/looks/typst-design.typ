// The numbers of typst-design that a look here follows, as the Rust of `src/typst_design.rs`.
// `nix run .#typst-design` writes that file, and `nix flake check` compares it with what this one says.
#import "@local/typst-design:0.1.0": (
  label-text, legibility, paper-dark, quiet, quiet-dark, quietness, ramp-from, ramps, ratio, shade, stops, text-needs,
)

/// A number as a Rust `f64`.
#let f64(x) = {
  let digits = str(calc.round(float(x), digits: 6))
  let decimal = if digits.contains(".") { digits } else { digits + ".0" }
  decimal.replace(regex("(\.\d{3})(\d+)"), m => m.captures.join("_"))
}

#let colour(c) = {
  let (l, c, h, ..) = oklch(c).components()
  "oklch(" + (l, c, h.deg()).map(f64).join(", ") + ")"
}

#let ends(g) = g.stops().map(((c, _)) => c)

#let ramp(g) = "Ramp::between(" + ends(g).map(colour).join(", ") + ")"

#let shown(c) = "\"" + rgb(c).to-hex() + "\""

#let need((lc, ratio)) = "Need { lc: " + f64(lc) + ", ratio: " + f64(ratio) + " }"

#let const(name, type, value, says) = "/// " + says + "\npub const " + name + ": " + type + " = " + value + ";\n"
#let number(name, value, says) = const(name, "f64", f64(value), says)

// `ramp-from` has its turn and its pale end as defaults, and `quiet-dark` has its factor in its body. Typst reads
// neither, so they are measured.
#let (dark, pale) = ends(ramp-from(oklch(50%, 0.1, 100deg))).map(c => oklch(c).components())
#let night = oklch(quiet-dark(ramps.maroon, 50%, ground: black)).components().at(0) / 50%

// `label-text` has its tracking as a default too. A second letter makes a label wider by itself and the tracking.
#let tracking() = {
  let second(..tracked) = {
    let width(letters) = measure(label-text(letters, size: 100pt, ..tracked)).width
    width("HH") - width("H")
  }
  (second() - second(tracking: 0em)) / 100pt
}

#let tones((g, ramp)) = {
  let each(tone) = "[" + (stops.fill, stops.rule, stops.line).map(t => shown(tone(g, t))).join(", ") + "]"
  (
    "Tones {",
    "ramp: " + ramp + ",",
    "strong: " + shown(shade(g, stops.strong)) + ",",
    "day: " + each(quiet) + ",",
    "night: " + each(quiet-dark) + ",",
    "},",
  ).join("\n")
}

#context [#metadata((
  "//! Written by Typst from `looks/typst-design.typ`; do not edit. `nix run .#typst-design` writes it again.\n",
  "use crate::look::{Need, Ramp, oklch};\n",
  const("MAROON", "Ramp", ramp(ramps.maroon), "`ramps.maroon`"),
  number("TURN", (pale.at(2) - dark.at(2)).deg(), "How far the hue of a `ramp-from` turns, in degrees."),
  number("PALE_END", pale.at(1), "The chroma at the light end of a `ramp-from`."),
  number("STRONG", stops.strong, "`stops.strong`"),
  number("LINE", stops.line, "`stops.line`"),
  number("RULE", stops.rule, "`stops.rule`"),
  number("FILL", stops.fill, "`stops.fill`"),
  number("QUIETNESS", quietness, "`quietness`"),
  number("NIGHT", night, "How many times farther `quiet-dark` stands from its paper than `quiet` from white."),
  number("LEGIBILITY", legibility, "`legibility`"),
  ..text-needs.pairs().map(((name, it)) => const(upper(name), "Need", need(it), "`text-needs." + name + "`")),
  number("RATIO", ratio, "`ratio`"),
  number("TRACKING", tracking(), "The space after each letter of a `label-text`, in em."),
  "/// What Typst shows of one ramp: `shade` at `STRONG`, then `quiet` and `quiet-dark` at `FILL`, `RULE` and `LINE`.",
  "#[cfg(test)]\npub struct Tones {",
  "pub ramp: Ramp,\npub strong: &'static str,\npub day: [&'static str; 3],\npub night: [&'static str; 3],\n}\n",
  "#[cfg(test)]",
  number("PAPER_DARK", oklch(paper-dark).components().at(0), "The lightness of `paper-dark`, on which `night` stands."),
  "#[cfg(test)]\npub const TONES: [Tones; 5] = [",
  ..(ramps.maroon, ramps.sienna, ramps.blue).map(g => (g, ramp(g))).map(tones),
  ..(oklch(52%, 0.19, 257deg), oklch(70%, 0.05, 140deg)).map(c => (ramp-from(c), "Ramp::through(" + colour(c) + ")")).map(tones),
  "];",
).join("\n")) <rust>]
