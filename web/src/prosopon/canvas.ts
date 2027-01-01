// A page's own pictures, each drawn on a canvas from a `scene` that the program's module writes as numbers
// (`Scene::fills` in `crates/scene`). `canvas.parts` gives the host the parts, so a view places a picture with
// `foreign("ring", key, props)` and its size with the style of the element around it: the canvas fills that element and
// gives it no height. A picture is hidden from a screen reader, so the page says in words what it shows.
//
// A picture is decoration unless the page says that it is a reading. A reading is a picture whose movement is what it
// says, so that holding it still would say something false: the hand of a clock is one, and dots that drift behind a
// title are decoration.
//
// A picture is drawn again when something it read is no longer what it was: its props, its size, the screen's pixels, a
// colour, a cell, or the time, which is never what it was. So a picture that does not read `now` stands until what it is
// made from changes, and asks for no frame while it stands.

import type host from "./host"

export namespace canvas {
  // Behind this key a cell gives its value to the canvas alone, so a picture reads a cell by `read` and is woken by it.
  const heard = Symbol("heard")

  // A value of the page that pictures are drawn from and their props do not say, such as the sound that plays. `set` says
  // that it has moved, also when it is the same object, changed inside. A cell nobody sets is at rest.
  export const cell = <T>(first: T) => {
    let value = first
    let version = 0
    const hearing = new Set<() => void>()
    return {
      set: (next: T): void => {
        value = next
        version++
        hearing.forEach(moved => moved())
      },
      [heard]: (moved: () => void) => {
        hearing.add(moved)
        const read = version
        return { value, stands: () => version === read, letGo: () => void hearing.delete(moved) }
      },
    }
  }
  export type Cell<T> = ReturnType<typeof cell<T>>

  // What a picture is drawn from. `props` is what the view last said of it, `wide` and `high` the size of its element in
  // CSS pixels, and `ink` reads a colour of the stylesheet, `ink("--accent")`, as `0xrrggbbaa`. A colour is known by its
  // text, so a dark theme writes another text, and not one `light-dark(…)`. `now` is the frame's time in milliseconds: a
  // picture that reads it is drawn at each frame that is seen, so it is read only while the picture moves. `read` gives what a cell
  // holds. What a picture takes from anywhere else is not seen to change.
  export type Seen = {
    readonly props: string
    readonly wide: number
    readonly high: number
    readonly now: number
    readonly ink: (name: string) => number
    readonly read: <T>(cell: Cell<T>) => T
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

  // Whether the person can see the picture, or nearly: one a quarter of a screen above or below the window is drawn before
  // it is scrolled to. In a box that scrolls by itself it is drawn once it shows.
  type Place = "Near" | "Away"

  type Shown = { readonly say: (props: string) => void; readonly gone: () => void }

  // Draws the picture, and then again each time something it read is no longer what it was, while it is near the screen.
  // For a person who asked for less motion, the time and the cells that decoration read stand still. A picture that throws
  // is tried again when something it read changes, and the console has each reason.
  const show = (picture: Picture | Reading, first: string): readonly [HTMLCanvasElement, Shown] => {
    const draw = typeof picture === "function" ? picture : picture.reading
    const box = document.createElement("canvas")
    box.setAttribute("aria-hidden", "true")
    // Without `contain` the canvas's own size in pixels would push the element it fills. The transition is how the browser
    // says that a colour changed, whatever changed it: each colour the picture read is a shadow, which has no size and
    // shows nothing.
    box.style.cssText = "display:block;width:100%;height:100%;contain:size;transition:box-shadow 1ms"
    const pen = penOf(box)
    const still = matchMedia("(prefers-reduced-motion: reduce)")
    const style = getComputedStyle(box)
    const said = (name: string): string => style.getPropertyValue(name).trim()
    const holds = (): boolean => typeof picture === "function" && still.matches
    const moving = (stands: () => boolean) => (): boolean => holds() || stands()
    // A cell that is set wakes no decoration that is held, so one set at each frame asks for none.
    const moved = (): void => (holds() ? undefined : ask())
    let props = first
    let place: Place = "Away"
    // The frame asked for, 0 while none is.
    let asked = 0
    // One check for each thing the last draw read: whether it is still what it was. Nothing is drawn yet.
    let checks: (() => boolean)[] = [() => false]
    let letGos: (() => void)[] = []
    const stands = (): boolean => checks.every(same => same())
    const ask = (): void => {
      if (place === "Near" && asked === 0) asked = requestAnimationFrame(frame)
    }
    const frame = (now: number): void => {
      asked = 0
      const [wide, high, k] = [box.clientWidth, box.clientHeight, devicePixelRatio]
      if (wide === 0 || high === 0 || stands()) return
      const from = [props, wide, high, k]
      checks = [() => [props, box.clientWidth, box.clientHeight, devicePixelRatio].every((x, n) => x === from[n])]
      letGos.forEach(letGo => letGo())
      letGos = []
      const inks = new Set<string>()
      const seen: Seen = {
        props,
        wide,
        high,
        get now() {
          checks.push(moving(() => false))
          return now
        },
        ink: name => {
          const text = said(name)
          checks.push(() => said(name) === text)
          inks.add(name)
          return colour(name, text)
        },
        read: cell => {
          const { value, stands, letGo } = cell[heard](moved)
          checks.push(moving(stands))
          letGos.push(letGo)
          return value
        },
      }
      try {
        const words = draw(seen)
        const [across, down] = [Math.round(wide * k), Math.round(high * k)]
        if (box.width !== across || box.height !== down) Object.assign(box, { width: across, height: down })
        else pen.clearRect(0, 0, across, down)
        play(pen, k, words)
      } finally {
        box.style.boxShadow = [...inks].map(name => `0 0 var(${name}, transparent)`).join()
        // The time was read, or something changed while the picture was drawn.
        if (!stands()) ask()
      }
    }
    const end = new AbortController()
    const { signal } = end
    box.addEventListener("transitionrun", ask)
    still.addEventListener("change", ask, { signal })
    const pixels = (): void =>
      matchMedia(`(resolution: ${devicePixelRatio}dppx)`).addEventListener("change", () => (ask(), pixels()), { once: true, signal })
    pixels()
    const sizes = new ResizeObserver(ask)
    sizes.observe(box)
    // Also told when the element leaves the document or comes back to it.
    const places = new IntersectionObserver(
      entries => {
        place = entries.at(-1)!.isIntersecting ? "Near" : "Away"
        if (place === "Near") return ask()
        cancelAnimationFrame(asked)
        asked = 0
      },
      { rootMargin: "25%" },
    )
    places.observe(box)
    const say = (next: string): void => ((props = next), ask())
    // A layer that is leaving keeps the canvas a while (`leaving.ts`), so it is Away for good.
    const gone = (): void => {
      place = "Away"
      end.abort()
      sizes.disconnect()
      places.disconnect()
      letGos.forEach(letGo => letGo())
      cancelAnimationFrame(asked)
    }
    return [box, { say, gone }]
  }

  // The parts of a page whose view names these pictures. A name the page has no picture for is a fault of the page, and
  // stops the draw that says it.
  export const parts = (pictures: { readonly [name: string]: Picture | Reading }): host.Parts => {
    const all = new Map(Object.entries(pictures))
    const shownAt = new Map<Node, Shown>()
    return {
      draw: (kind, _, props) => {
        const picture = all.get(kind)
        if (picture === undefined) throw new Error(`the view draws a part "${kind}", which this page does not have`)
        const [box, shown] = show(picture, props)
        shownAt.set(box, shown)
        return box
      },
      refresh: (node, _kind, _key, props) => {
        shownAt.get(node)!.say(props)
        return true
      },
      gone: node => {
        shownAt.get(node)!.gone()
        shownAt.delete(node)
      },
    }
  }
}
export default canvas
