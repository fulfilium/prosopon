// A page's own pictures, each drawn on a canvas from a `scene` that the program's module writes as numbers
// (`Scene::fills` in `crates/scene`). `canvas.parts` gives the host the parts, so a view places a picture with
// `foreign("ring", key, props)` and its size with the style of the element around it: the canvas fills that element and
// gives it no height. A picture is hidden from a screen reader, so the page says in words what it shows.
//
// A picture is decoration unless the page says that it is a reading. A reading is a picture whose movement is what it
// says, so that holding it still would say something false: the hand of a clock is one, and dots that drift behind a
// title are decoration.

import type host from "./host"

export namespace canvas {
  // What a picture is drawn from. `props` is what the view last said of it, `wide` and `high` the size of its element in
  // CSS pixels, `now` the frame's time in milliseconds, and `ink` reads a colour of the stylesheet, `ink("--accent")`, as
  // `0xrrggbbaa`. A colour is known by its text, so a dark theme writes another text, and not one `light-dark(…)`.
  export type Seen = {
    readonly props: string
    readonly wide: number
    readonly high: number
    readonly now: number
    readonly ink: (name: string) => number
  }
  export type Picture = (seen: Seen) => Uint32Array
  export type Reading = { readonly reading: Picture }

  // The numbers of one fill, `scene::FILL`: six that place it, five of its rectangle, and its colour.
  const FILL = 12

  const penOf = (box: HTMLCanvasElement, settings?: CanvasRenderingContext2DSettings): CanvasRenderingContext2D => {
    const pen = box.getContext("2d", settings)
    if (pen === null) throw new Error("this browser gives no canvas to draw on")
    return pen
  }

  // A colour's text as `0xrrggbbaa`: one pixel is painted with it and read back.
  const known = new Map<string, number>()
  let one: CanvasRenderingContext2D | undefined
  const colour = (name: string, text: string): number => {
    const held = known.get(text)
    if (held !== undefined) return held
    const pen = (one ??= penOf(Object.assign(document.createElement("canvas"), { width: 1, height: 1 }), { willReadFrequently: true }))
    // A text that names no colour leaves the last one standing.
    const after = (last: string): string => {
      pen.fillStyle = last
      pen.fillStyle = text
      return pen.fillStyle
    }
    if (after("#000") !== after("#fff")) throw new Error(`${name} is no colour a canvas can draw: "${text}"`)
    pen.clearRect(0, 0, 1, 1)
    pen.fillRect(0, 0, 1, 1)
    const rgba = new DataView(pen.getImageData(0, 0, 1, 1).data.buffer).getUint32(0)
    known.set(text, rgba)
    return rgba
  }

  // Draws the fills in order; `k` is how many of the canvas's pixels one of the page's is.
  const play = (pen: CanvasRenderingContext2D, k: number, words: Uint32Array): void => {
    const numbers = new Float32Array(words.buffer, words.byteOffset, words.length)
    const at = (n: number): number => numbers[n]!
    let last: number | undefined
    for (let n = 0; n < words.length; n += FILL) {
      const rgba = words[n + 11]!
      if (rgba !== last) pen.fillStyle = `#${rgba.toString(16).padStart(8, "0")}`
      last = rgba
      pen.setTransform(k * at(n), k * at(n + 1), k * at(n + 2), k * at(n + 3), k * at(n + 4), k * at(n + 5))
      const [x, y, w, h, round] = [at(n + 6), at(n + 7), at(n + 8), at(n + 9), at(n + 10)]
      if (round === 0) {
        pen.fillRect(x, y, w, h)
      } else {
        pen.beginPath()
        pen.roundRect(x, y, w, h, round)
        pen.fill()
      }
    }
    pen.resetTransform()
  }

  type Shown = { props: string; frame: number }

  // Draws the picture at each frame of the screen until it is let go. For a person who asked for less motion, decoration
  // is drawn again only when its props, its size, the screen's pixels or a colour it uses has changed, so what else it
  // reads is not seen before then. A picture that throws is tried again at the next frame, and the console has each reason.
  const show = (picture: Picture | Reading, props: string): readonly [HTMLCanvasElement, Shown] => {
    const draw = typeof picture === "function" ? picture : picture.reading
    const box = document.createElement("canvas")
    box.setAttribute("aria-hidden", "true")
    // Without `contain` the canvas's own size in pixels would push the element it fills.
    box.style.cssText = "display:block;width:100%;height:100%;contain:size"
    const pen = penOf(box)
    const still = matchMedia("(prefers-reduced-motion: reduce)")
    const style = getComputedStyle(box)
    const said = (name: string): string => style.getPropertyValue(name).trim()
    const shown: Shown = { props, frame: 0 }
    const inks = new Map<string, string>()
    let drawn: readonly unknown[] = []
    const frame = (now: number): void => {
      shown.frame = requestAnimationFrame(frame)
      const [wide, high, k] = [box.clientWidth, box.clientHeight, devicePixelRatio]
      const from = [shown.props, wide, high, k]
      const same = (): boolean => from.every((x, n) => x === drawn[n]) && [...inks].every(([name, text]) => said(name) === text)
      const stands = (): boolean => typeof picture === "function" && still.matches && same()
      if (wide > 0 && high > 0 && !stands()) {
        inks.clear()
        const ink = (name: string): number => {
          const text = said(name)
          inks.set(name, text)
          return colour(name, text)
        }
        const words = draw({ props: shown.props, wide, high, now, ink })
        const [across, down] = [Math.round(wide * k), Math.round(high * k)]
        if (box.width !== across || box.height !== down) Object.assign(box, { width: across, height: down })
        else pen.clearRect(0, 0, across, down)
        play(pen, k, words)
        drawn = from
      }
    }
    shown.frame = requestAnimationFrame(frame)
    return [box, shown]
  }

  // The parts of a page whose view names these pictures. A name the page has no picture for is a fault of the page, and
  // stops the draw that says it.
  export const parts = (pictures: { readonly [name: string]: Picture | Reading }): host.Parts => {
    const all = new Map(Object.entries(pictures))
    const held = new Map<Node, Shown>()
    return {
      draw: (kind, _, props) => {
        const picture = all.get(kind)
        if (picture === undefined) throw new Error(`the view draws a part "${kind}", which this page does not have`)
        const [box, shown] = show(picture, props)
        held.set(box, shown)
        return box
      },
      refresh: (node, _kind, _key, props) => {
        held.get(node)!.props = props
        return true
      },
      gone: node => {
        cancelAnimationFrame(held.get(node)!.frame)
        held.delete(node)
      },
    }
  }
}
export default canvas
