// A button's act with its time: the instant at which it acts. `press` acts at the click, as any button, and says the
// click's instant; `down` acts as the finger comes down, and says that instant. And the keys pressed anywhere on the page.

import control from "./control"
import layers from "./layers"
import scroll from "./scroll"

export type PressOn = "press" | "down"

const activates = (ev: KeyboardEvent): boolean => ev.key === "Enter" || ev.key === " "

// The wall clock's milliseconds at an event, from how long ago it was: `timeStamp` alone counts from the page's start on
// a clock that a sleeping device may stop.
const moment = (stamp: number): number => Math.round(Date.now() - (performance.now() - stamp))

// What is left of the press that acted as it began: its click, or its key coming up, and the key's repeats, which `to`
// hears where it is an element that hears strokes and is still asked. The rest does nothing, whatever stands there by then, so it is heard
// here and not on the button, which the act may have redrawn or removed.
const spent: { click: boolean; key: { readonly name: string; readonly chord: boolean; readonly to: Element | null } | null } = { click: false, key: null }
let listening = false

function spend(): void {
  if (listening) return
  listening = true
  const drop = (ev: Event): void => (ev.preventDefault(), ev.stopPropagation())
  // The next press is a new one, also where this one ended with no click: a scroll, or a finger that slid off.
  addEventListener("pointerdown", ev => void (ev.isPrimary && (spent.click = false)), true)
  addEventListener("click", ev => {
    // A screen reader's click has no `detail`, and is no finger's.
    if (spent.click && ev.isTrusted && ev.detail > 0) (drop(ev), (spent.click = false))
  }, true)
  addEventListener("keydown", ev => {
    if (ev.key !== spent.key?.name) return
    if (!ev.repeat) {
      spent.key = null
      return
    }
    drop(ev)
    // With Control let go it is another key.
    if (chord(ev) !== spent.key.chord) return
    const to = asked().find(e => e === spent.key?.to)
    if (to !== undefined) hearers.get(to)?.(struck(ev))
  }, true)
  addEventListener("keyup", ev => {
    if (ev.key === spent.key?.name) (drop(ev), (spent.key = null))
  }, true)
}

// What each element that hears strokes does with one; it says whether it took it.
const hearers = new Map<Element, (words: string) => boolean>()

// A key that types a sign with AltGr holds Control and Alt on some systems, and is a sign all the same.
const typing = (ev: KeyboardEvent): boolean => ev.getModifierState("AltGraph")
// On an Apple keyboard the Command key makes the chords of Control. The two together are the system's.
const apple = (): boolean => /^(Mac|iP)/.test(navigator.platform)
const chord = (ev: KeyboardEvent): boolean => (ev.ctrlKey || (ev.metaKey && apple())) && !typing(ev)

// A stroke as `Struck::read` reads it.
const stroke = (at: number, again: boolean, ctrl: boolean, name: string): string => [at, again ? "1" : "", ctrl ? "1" : "", name].join("\0")
const struck = (ev: KeyboardEvent): string => stroke(moment(ev.timeStamp), ev.repeat, chord(ev), ev.key)

// The browser's own: a key with Alt or the system's key, a letter with Control and Shift, and Shift with a key that types
// no sign. A sign with Control can need Shift to be typed. And a composition's keys: Safari says the one that ends it
// after the composition, which only the code 229 tells.
const browsers = (ev: KeyboardEvent): boolean =>
  ev.isComposing || ev.keyCode === 229 || (ev.metaKey && (!apple() || ev.ctrlKey)) || (ev.altKey && !typing(ev)) || (ev.shiftKey && ((chord(ev) && /^\p{L}$/u.test(ev.key)) || ev.key.length > 1 || ev.key === " "))

// Escape in a field, which the field has only if it takes it, and says so by preventing it: it is heard on its way up.
const rising = (ev: KeyboardEvent): boolean => ev.key === "Escape" && ev.target instanceof Element && ev.target.matches(":read-write")

// Whether a key is the focused element's own: what is typed into a field, a key that moves a slider or a divider, or Space
// and Enter on a control that shows the keyboard's focus. A heading that a page focused is no control, and keeps neither.
const theirs = (ev: KeyboardEvent, at: Element, reached: Element | null): boolean =>
  !chord(ev) &&
  (at.matches(":read-write, select") ||
    (ev.key.length > 1 && at.matches("input[type=range], input[type=radio], [role=separator]")) ||
    (at === reached && activates(ev) && at.matches(control.CONTROL)))

// The tile of what the person last touched or focused: a tap focuses nothing in some browsers. The tile, since a redraw
// may take away what was touched.
let last: Element | null = null

// Whether an element is on the screen. One with `display: contents` has no box, and shows where its parent does.
const shows = (e: Element): boolean =>
  getComputedStyle(e).display === "contents" ? e.parentElement !== null && shows(e.parentElement) : e.checkVisibility({ visibilityProperty: true })

// Who hears a stroke, in the order they are asked: what the focus is in, from the inside out, and then the others in the
// document's order. Nothing under the layer on top hears it, and nothing in another tile.
const asked = (): readonly Element[] => {
  const tile = last?.isConnected ? last : null
  // The last layer that shows is the one on top: a tile that is behind keeps its sheet, hidden.
  const over = [...document.querySelectorAll<HTMLElement>("[data-layer]")].filter(e => e.checkVisibility()).at(-1)
  const parts = over === undefined ? [document.documentElement] : layers.free(over)
  const all = [...hearers.keys()]
    .filter(e => parts.some(part => part.contains(e)) && shows(e) && e.closest("[inert]") === null)
    .sort((a, b) => (a.compareDocumentPosition(b) & Node.DOCUMENT_POSITION_FOLLOWING ? -1 : 1))
  // With no tile touched, the first that hears keys is asked.
  const its = tile ?? all.map(scroll.tileOf).find(t => t !== null) ?? null
  const open = all.filter(e => [null, its].includes(scroll.tileOf(e)))
  const holds = (e: Element): boolean => e.contains(document.activeElement)
  return [...open.filter(holds).reverse(), ...open.filter(e => !holds(e))]
}

let hearing = false

function hear(): void {
  if (hearing) return
  hearing = true
  // The style names the chords as this keyboard does.
  document.documentElement.toggleAttribute("data-apple", apple())
  // First, so that what is left of a key that was heard is dropped before it is read here.
  spend()
  // A finger's focus and a keyboard's differ only as the focus comes: a key that follows makes either one visible.
  let reached: Element | null = null
  const touched = (ev: Event): void => {
    if (ev.target instanceof Element) last = scroll.tileOf(ev.target) ?? last
  }
  addEventListener("pointerdown", touched, true)
  addEventListener("focusin", ev => {
    touched(ev)
    reached = ev.target instanceof Element && ev.target.matches(":focus-visible") ? ev.target : null
  }, true)
  // A key held since before this page heard it means nothing.
  const meant = (ev: KeyboardEvent): boolean => !ev.repeat && !browsers(ev)
  const give = (ev: KeyboardEvent): void => {
    const words = struck(ev)
    const took = asked().find(e => hearers.get(e)?.(words))
    if (took === undefined) return
    ev.preventDefault()
    ev.stopPropagation()
    spent.key = { name: ev.key, chord: chord(ev), to: took }
  }
  // In the capture phase, so that a button the finger left focused does not press itself with a key that means more here.
  addEventListener("keydown", ev => {
    if (!meant(ev) || rising(ev)) return
    if (document.activeElement !== null && theirs(ev, document.activeElement, reached)) return
    give(ev)
  }, true)
  addEventListener("keydown", ev => void (meant(ev) && rising(ev) && !ev.defaultPrevented && give(ev)))
}

/** Says each stroke that `e` is asked for to `say`, which answers whether it took it, until the returned function is called. */
export function strokes(e: Element, say: (words: string) => boolean): () => void {
  hear()
  hearers.set(e, say)
  return () => void hearers.delete(e)
}

/** Gives the key `name`, with Control or not, to what a key pressed now would be given to, with no keyboard event, so a
 *  focused field keeps none of it; says whether it was taken. What is under the layer on top is not asked. A button in a
 *  sheet that it shuts strikes after that: the page takes the press as it is dispatched, so a listener on `document` for
 *  the same event finds the sheet gone. */
export function strike(name: string, ctrl: boolean): boolean {
  const words = stroke(Date.now(), false, ctrl, name)
  return asked().some(e => hearers.get(e)?.(words) === true)
}

/** Says each press of `e` to `say` with its moment, until the returned function is called. */
export function pressed(e: Element, on: PressOn, say: (moment: number) => void): () => void {
  const until = new AbortController()
  const hear = <K extends keyof HTMLElementEventMap>(name: K, f: (ev: HTMLElementEventMap[K]) => void): void =>
    e.addEventListener(name, f as EventListener, { signal: until.signal })

  if (on === "down") {
    spend()
    // Each finger that lands presses; a mouse by its main button.
    hear("pointerdown", ev => {
      if (ev.button !== 0 || e.matches(":disabled")) return
      // Only the first finger makes a click.
      if (ev.isPrimary) spent.click = true
      // Tells the scene harness that the press has landed, before the act can move or replace the button.
      e.dispatchEvent(new Event("prosopon:taken", { bubbles: true }))
      say(moment(ev.timeStamp))
    })
    hear("keydown", ev => {
      if (!activates(ev)) return
      ev.preventDefault()
      if (ev.repeat) return
      spent.key = { name: ev.key, chord: chord(ev), to: null }
      say(moment(ev.timeStamp))
    })
    // A click that no pointer and no key made is a screen reader's.
    hear("click", ev => void (ev.detail === 0 && say(moment(ev.timeStamp))))
  } else {
    // Space's click comes as the key comes up, so it says that instant.
    hear("click", ev => say(moment(ev.timeStamp)))
  }
  return () => until.abort()
}
