// The DOM painter: applies a program's patches (`crates/viewtree/src/patch.rs`) and reports events by element id.

import { EVENTS, OP, TAGS } from "../wire/generated/viewtree"
import files from "./files"
import { code } from "./code"
import { instant } from "./instant"
import leaving from "./leaving"
import { slid } from "./slide"
import { listen, pressed, strokes, touched } from "./press"
import stay from "./stay"

export namespace painter {
  export type Foreign = (kind: string, key: string, props: string) => Node
  // True when the host brought a part to new props in place; false when the painter is to draw it anew.
  export type Refresh = (node: Node, kind: string, key: string, props: string) => boolean
  // The host lets go of a part that the painter takes out of the page.
  export type Gone = (node: Node, kind: string, key: string) => void
  // What the host gives for a block (a part of the view that is the host's own content, kept under a key) and for the
  // addresses a view may name. A block shows `plain` of its fallback text at first. `held` answers how to draw the
  // content the host holds for its key, or null, and the block shows that drawing if it still shows that key then, so a
  // block given up costs nothing. `owns` says whether a path is the application's own: only such a path loads as an
  // `src` or a `poster`, and one opens in a new tab as a link.
  export type Door = {
    readonly plain: (text: string) => HTMLElement
    readonly held: (key: string) => Promise<Drawing | null>
    readonly owns: (path: string) => boolean
  }
  // A block's content as the host draws it, given the block's fallback text.
  export type Drawing = (fallback: string) => HTMLElement
  // A door for a host that draws no block and owns no path.
  export const PLAIN: Door = {
    plain: text => Object.assign(document.createElement("div"), { textContent: text }),
    held: () => Promise.resolve(null),
    owns: () => false,
  }
  // Answers whether the view took it: an event no handler takes (a key left to the browser) keeps its own effect.
  // `at` is what the person touched, which the host marks busy while the press waits: the painted element that carries an
  // intent, the one that holds the focus under a key handler, the one that submitted a form; none for the rest.
  export type Report = (id: number, on: number, words: string, at: number | null) => boolean
  // `id` is the id the program knows a painted node by; none for a node the host drew.
  export type T = { readonly apply: (patches: Uint8Array) => void; readonly id: (n: Node) => number | undefined; readonly node: (id: number) => Node | undefined; readonly destroy: () => void }

  type Reader = { readonly bytes: Uint8Array; at: number }

  const byte = (r: Reader): number => {
    const b = r.bytes[r.at]
    if (b === undefined) throw new Error(`patches end inside a patch at byte ${r.at}`)
    r.at += 1
    return b
  }

  const varint = (r: Reader): number => {
    let n = 0
    for (let shift = 0; shift < 35; shift += 7) {
      const b = byte(r)
      n |= (b & 0x7f) << shift
      if ((b & 0x80) === 0) return n >>> 0
    }
    throw new Error(`a number longer than five bytes at byte ${r.at}`)
  }

  const utf8 = new TextDecoder()
  const string = (r: Reader): string => {
    const n = varint(r)
    const s = utf8.decode(r.bytes.subarray(r.at, r.at + n))
    r.at += n
    return s
  }

  // Only an address inside the app, an `http(s):` or `mailto:` one, or a path the door owns is a link; anything else is
  // dropped. An outside one or an owned path opens a new tab with no handle back on this one, whatever the view asked.
  type Href = "Inside" | "Outside" | "Refused"
  const hrefOf = (href: string, owns: Door["owns"]): Href =>
    href.startsWith("#") ? "Inside" : /^(https?:|mailto:)/i.test(href) || owns(href) ? "Outside" : "Refused"

  const field = (e: Element): e is HTMLInputElement | HTMLTextAreaElement => e instanceof HTMLInputElement || e instanceof HTMLTextAreaElement

  // The event's words in the format `node.rs` reads: a field's value, a key as `Key::print`, `"1"` for a details open.
  const said = (name: string, e: Element, ev: Event): string =>
    name === "keydown" && ev instanceof KeyboardEvent
      ? `${ev.ctrlKey ? 1 : 0}${ev.metaKey ? 1 : 0}${ev.shiftKey ? 1 : 0}${ev.key}\0${field(e) ? e.value : ""}`
      : name === "toggle" && e instanceof HTMLDetailsElement
        ? e.open ? "1" : ""
        : field(e) ? e.value
        : ev.target instanceof Element && field(ev.target) ? ev.target.value
        : ""

  // `gone` hears each foreign part the painter takes out, so the host can stop what it started for it.
  //
  // An element the view marks `data-layer` is the window's (a sheet, a scrim): the painter draws it in `layer`, above
  // the page and every tile beside it, and leaves an empty text in its place, which the patches that place its siblings
  // find. Its parts, its listeners and its removal stay the view's. With no layer, it stays in place.
  export const create = (
    root: HTMLElement,
    foreign: Foreign,
    door: Door,
    report: Report,
    gone: Gone = () => {},
    refresh: Refresh = () => false,
    layer: HTMLElement | null = null,
  ): T => {
    listen()
    const nodes = new Map<number, Node>([[0, root]])
    // A layered element's place among its siblings, and the element a place holds.
    const places = new Map<Node, Text>()
    const held = new Map<Node, HTMLElement>()
    const spot = (n: Node): Node => places.get(n) ?? n
    const ids = new WeakMap<Node, number>()
    // Each foreign part's kind and key, so new props ask the host for the same part again.
    const foreigns = new Map<number, readonly [string, string]>()
    // Each block's key, so an answer for a key the block no longer shows is dropped.
    const keys = new Map<number, string>()
    const heard = new Map<string, () => void>() // how to stop hearing
    // A stop can hold its element (`strokes` keeps it in a map), so an entry leaves only by being called.
    const hush = (key: string): void => (heard.get(key)?.(), void heard.delete(key))

    // What this step made, and of that what came: a thing put into one that stood before the step. The parts of a new
    // thing come with it.
    const made = new Set<Node>()
    const came = new Set<HTMLElement>()
    // `data-came` says it to the CSS until the animation that the CSS gives it is over, at once where it gives none.
    const enter = (): void => {
      for (const e of came) (stay.stands(e), (e.dataset["came"] = ""))
      for (const e of came) void Promise.allSettled(e.getAnimations().map(a => a.finished)).then(() => e.removeAttribute("data-came"))
      made.clear()
      came.clear()
    }

    const node = (id: number): Node => {
      const n = nodes.get(id)
      if (n === undefined) throw new Error(`no node ${id}`)
      return n
    }
    const element = (id: number): Element => {
      const n = node(id)
      if (!(n instanceof Element)) throw new Error(`node ${id} is not an element`)
      return n
    }
    const placed = (id: number, n: Node, parent: number, before: number): void => {
      nodes.set(id, n)
      ids.set(n, id)
      const into = node(parent)
      into.insertBefore(n, before === 0 ? null : spot(node(before - 1)))
      if (n instanceof HTMLElement && parent !== 0 && !made.has(into)) came.add(n)
      made.add(n)
    }
    const lift = (e: HTMLElement): void => {
      if (layer === null || places.has(e)) return
      const place = document.createTextNode("")
      e.parentNode?.replaceChild(place, e)
      layer.appendChild(e)
      places.set(e, place)
      held.set(place, e)
    }
    const lower = (e: Element): void => {
      const place = places.get(e)
      if (place === undefined) return
      place.parentNode?.replaceChild(e, place)
      places.delete(e)
      held.delete(place)
    }
    const forget = (n: Node): void => {
      const lifted = held.get(n)
      if (lifted !== undefined) {
        held.delete(n)
        places.delete(lifted)
        forget(lifted)
        return leaving.leave(lifted)
      }
      const id = ids.get(n)
      if (id === undefined) return
      nodes.delete(id)
      for (const e of EVENTS) hush(`${id}:${e}`)
      const part = foreigns.get(id)
      if (part !== undefined) {
        foreigns.delete(id)
        return gone(n, ...part)
      }
      if (keys.delete(id)) return
      n.childNodes.forEach(forget)
    }

    const replaced = (id: number, now: Node): Node => {
      const was = node(id)
      nodes.set(id, now)
      ids.set(now, id)
      was.parentNode?.replaceChild(now, was)
      return was
    }

    // `fallback` now, and the door's element for `key` once it answers, if the block still shows `key` then.
    const block = (id: number, key: string, fallback: string): HTMLElement => {
      keys.set(id, key)
      void door.held(key).then(drawing => {
        if (drawing !== null && keys.get(id) === key) replaced(id, drawing(fallback))
      })
      return door.plain(fallback)
    }

    // `data-prop-x` is also the custom property `--x` of the element, the one way a view hands a number to the CSS (a
    // sheet's offset and the keyboard's height). Nothing else of the element's style is the view's.
    const PROP = "data-prop-"
    // A film plays on when its `src` goes, until it is told to load again, which leaves it empty.
    const drop = (e: Element, name: string): void => {
      e.removeAttribute(name)
      if (name === "src" && e instanceof HTMLMediaElement) e.load()
    }
    const set = (e: Element, name: string, value: string): void => {
      if (name.startsWith(PROP) && e instanceof HTMLElement) e.style.setProperty(`--${name.slice(PROP.length)}`, value)
      if (name === "value" && field(e)) {
        if (e.value !== value) e.value = value
        // Where the program has the knob, for when a finger leaves it somewhere else (`slide.ts`).
        if (e instanceof HTMLInputElement && e.type === "range") e.defaultValue = value
      } else if (name === "checked" && e instanceof HTMLInputElement) {
        e.checked = true
      } else if (name === "muted" && e instanceof HTMLMediaElement) {
        // The attribute mutes only what a page's own markup made: a film made here keeps its sound until the property says.
        e.muted = true
        e.setAttribute(name, value)
      } else if (name === "src" || name === "poster") {
        if (door.owns(value)) e.setAttribute(name, value)
        else drop(e, name)
      } else if (name === "data-instant" && e instanceof HTMLTimeElement) {
        e.setAttribute(name, value)
        instant(e, value)
      } else if (name === "data-code") {
        e.setAttribute(name, value)
        code(e, value)
      } else if (name !== "href") e.setAttribute(name, value)
      else {
        const h = hrefOf(value, door.owns)
        if (h === "Refused") return e.removeAttribute(name)
        e.setAttribute(name, value)
        if (h === "Outside") (e.setAttribute("target", "_blank"), e.setAttribute("rel", "noopener noreferrer"))
        else (e.removeAttribute("target"), e.removeAttribute("rel"))
      }
    }

    const apply = (patches: Uint8Array): void => {
      const r: Reader = { bytes: patches, at: 0 }
      while (r.at < patches.length) {
        const op = byte(r)
        switch (op) {
          case OP.Element: {
            const [id, parent, before] = [varint(r), varint(r), varint(r)]
            const tag = TAGS[byte(r)]
            if (tag === undefined) throw new Error(`no tag at byte ${r.at - 1}`)
            placed(id, document.createElement(tag), parent, before)
            break
          }
          case OP.Text: {
            const [id, parent, before] = [varint(r), varint(r), varint(r)]
            placed(id, document.createTextNode(string(r)), parent, before)
            break
          }
          case OP.Foreign: {
            const [id, parent, before] = [varint(r), varint(r), varint(r)]
            const [kind, key, props] = [string(r), string(r), string(r)]
            const part = foreign(kind, key, props)
            foreigns.set(id, [kind, key])
            placed(id, part, parent, before)
            break
          }
          case OP.Set: {
            const id = varint(r)
            const [name, value] = [string(r), string(r)]
            set(element(id), name, value)
            const e = element(id)
            if (name === "data-layer" && e instanceof HTMLElement) lift(e)
            break
          }
          case OP.Unset: {
            const e = element(varint(r))
            const name = string(r)
            if (name === "data-layer") lower(e)
            if (name === "value" && field(e)) e.value = ""
            if (name === "checked" && e instanceof HTMLInputElement) e.checked = false
            if (name === "muted" && e instanceof HTMLMediaElement) e.muted = false
            if (name === "data-code") e.replaceChildren()
            if (name === "href") (e.removeAttribute("target"), e.removeAttribute("rel"))
            if (name.startsWith(PROP) && e instanceof HTMLElement) e.style.removeProperty(`--${name.slice(PROP.length)}`)
            drop(e, name)
            break
          }
          case OP.Retext: {
            const id = varint(r)
            node(id).textContent = string(r)
            break
          }
          case OP.Reprop: {
            const id = varint(r)
            const props = string(r)
            const part = foreigns.get(id)
            if (part === undefined) throw new Error(`node ${id} is not a foreign part`)
            if (refresh(node(id), part[0], part[1], props)) break
            gone(replaced(id, foreign(part[0], part[1], props)), ...part)
            break
          }
          case OP.Move: {
            const [id, parent, before] = [varint(r), varint(r), varint(r)]
            node(parent).insertBefore(spot(node(id)), before === 0 ? null : spot(node(before - 1)))
            break
          }
          case OP.Remove: {
            const n = node(varint(r))
            const at = spot(n)
            at.parentNode?.removeChild(at)
            forget(at)
            break
          }
          case OP.Listen: {
            const id = varint(r)
            const on = byte(r)
            const name = EVENTS[on]
            if (name === undefined) throw new Error(`no event ${on}`)
            const e = element(id)
            if (name === "press" || name === "down") {
              heard.set(`${id}:${name}`, pressed(e, name, moment => void report(id, on, String(moment), null)))
              break
            }
            if (name === "fingers") {
              heard.set(`${id}:${name}`, touched(e, words => void report(id, on, words, null)))
              break
            }
            if (name === "slide") {
              if (!(e instanceof HTMLInputElement)) throw new Error(`node ${id} is no slider`)
              heard.set(`${id}:${name}`, slid(e, words => void report(id, on, words, null)))
              break
            }
            if (name === "stroke") {
              heard.set(`${id}:${name}`, strokes(e, words => report(id, on, words, null)))
              break
            }
            // A submit is reported, never performed: the page decides where it goes. Files are read whole first (`files.ts`).
            const listener: EventListener = (ev: Event) => {
              if (name === "intent") {
                // A click inside on an element carrying an intent reports that intent's words, as written; the view parses them.
                const at = ev.target instanceof Element ? ev.target.closest("[data-intent]") : null
                if (at !== null && e.contains(at)) report(id, on, at.getAttribute("data-intent") ?? "", ids.get(at) ?? null)
                return
              }
              if (name === "submit") ev.preventDefault()
              if (name === "change") {
                if (e instanceof HTMLInputElement && e.type === "file") void files.read(e).then(words => void report(id, on, words, null))
                return
              }
              const touched =
                name === "keydown" && document.activeElement !== null && e.contains(document.activeElement)
                  ? document.activeElement
                  : name === "submit" && ev instanceof SubmitEvent
                    ? ev.submitter
                    : null
              if (report(id, on, said(name, e, ev), touched === null ? null : (ids.get(touched) ?? null)) && name === "keydown") (ev.preventDefault(), ev.stopPropagation())
            }
            const type = name === "intent" ? "click" : name
            e.addEventListener(type, listener)
            heard.set(`${id}:${name}`, () => e.removeEventListener(type, listener))
            break
          }
          case OP.Unlisten: {
            const id = varint(r)
            const name = EVENTS[byte(r)]
            if (name === undefined || !heard.has(`${id}:${name}`)) throw new Error(`node ${id} does not hear that event`)
            hush(`${id}:${name}`)
            break
          }
          case OP.Block: {
            const [id, parent, before] = [varint(r), varint(r), varint(r)]
            const [key, fallback] = [string(r), string(r)]
            placed(id, block(id, key, fallback), parent, before)
            break
          }
          case OP.Rekey: {
            const id = varint(r)
            const [key, fallback] = [string(r), string(r)]
            if (!keys.has(id)) throw new Error(`node ${id} is not a block`)
            replaced(id, block(id, key, fallback))
            break
          }
          default:
            throw new Error(`no patch ${op} at byte ${r.at - 1}`)
        }
      }
      enter()
    }

    return { apply, id: n => ids.get(n), node: id => nodes.get(id), destroy: () => (heard.forEach((_, key) => hush(key)), foreigns.forEach((part, id) => gone(node(id), ...part)), held.forEach(e => e.remove()), root.replaceChildren()) }
  }
}
export default painter
