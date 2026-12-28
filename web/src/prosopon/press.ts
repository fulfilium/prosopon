// A button's act with its time: the instant the finger or the key went down, which the click that follows no longer says.
// `press` acts at the click, as any button; `down` acts as the finger comes down.

import layers from "./layers"

export type PressOn = "press" | "down"

const activates = (ev: KeyboardEvent): boolean => ev.key === "Enter" || ev.key === " "
const main = (ev: PointerEvent): boolean => ev.isPrimary && ev.button === 0

// The wall clock's milliseconds at an event, from how long ago it was: `timeStamp` alone counts from the page's start on
// a clock that a sleeping device may stop.
const moment = (stamp: number): number => Math.round(Date.now() - (performance.now() - stamp))

// What is left of the press that acted as it began, its click or its key coming up, or of a key that pressed by its name,
// its repeats too. It does nothing, whatever stands there by then, so it is heard here and not on the button, which the act
// may have redrawn or removed.
const spent: { click: boolean; key: string | null } = { click: false, key: null }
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
    if (ev.key !== spent.key) return
    if (ev.repeat) drop(ev)
    else spent.key = null
  }, true)
  addEventListener("keyup", ev => {
    if (ev.key === spent.key) (drop(ev), (spent.key = null))
  }, true)
}

// Whether a key is the focused element's own: what is typed into a field, or Space and Enter on a control that shows the
// keyboard's focus. A heading that a page focused is no control, and keeps neither.
const theirs = (ev: KeyboardEvent, at: Element, reached: Element | null): boolean =>
  at.matches(":read-write, select, input[type=range]") ||
  (at === reached && activates(ev) && at.matches("button, a[href], summary, input, [role=button]"))

const off = (e: Element): boolean => e.matches(':disabled, [aria-disabled="true"]') || e.closest("[inert]") !== null

let shortcutting = false

/** Lets a key press the element that names it in `aria-keyshortcuts`, wherever the person is on the page. */
export function shortcuts(): void {
  if (shortcutting) return
  shortcutting = true
  // First, so that what is left of a key it took is dropped before it is read here.
  spend()
  // A finger's focus and a keyboard's differ only as the focus comes: a key that follows makes either one visible.
  let reached: Element | null = null
  addEventListener("focusin", ev => (reached = ev.target instanceof Element && ev.target.matches(":focus-visible") ? ev.target : null), true)
  // In the capture phase, so that a button the finger left focused does not press itself with another button's key.
  addEventListener("keydown", ev => {
    if (ev.repeat && ev.key === spent.key) return
    if (ev.ctrlKey || ev.metaKey || ev.altKey || ev.shiftKey) return
    if (document.activeElement !== null && theirs(ev, document.activeElement, reached)) return
    const name = ev.key === " " ? "Space" : ev.key
    const named = [...document.querySelectorAll(`[aria-keyshortcuts~="${CSS.escape(name)}"]`)].filter(e =>
      e.checkVisibility({ visibilityProperty: true }))
    if (named.length === 0) return
    ev.preventDefault()
    ev.stopPropagation()
    spent.key = ev.key
    // A key held since before a button named it presses nothing.
    if (ev.repeat) return
    // The last layer that shows is the one on top: a tile that is behind keeps its sheet, hidden.
    const over = [...document.querySelectorAll<HTMLElement>("[data-layer]")].filter(e => e.checkVisibility()).at(-1)
    const button = named.find(e => (over === undefined || layers.free(over).some(part => part.contains(e))) && !off(e))
    if (button === undefined) return
    // A click no pointer made, with the key's instant: what every press listener reads as a press that says its own.
    const click = new MouseEvent("click", { bubbles: true, cancelable: true })
    Object.defineProperty(click, "timeStamp", { value: ev.timeStamp })
    button.dispatchEvent(click)
  }, true)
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
      spent.key = ev.key
      say(moment(ev.timeStamp))
    })
    // A click that no pointer and no key made is a screen reader's.
    hear("click", ev => void (ev.detail === 0 && say(moment(ev.timeStamp))))
  } else {
    // A click says by its `detail` whether a pointer made it. A screen reader's click has neither, and is its own moment.
    let finger: number | null = null
    let key: number | null = null
    hear("pointerdown", ev => void (main(ev) && (finger = ev.timeStamp)))
    hear("keydown", ev => void (activates(ev) && !ev.repeat && (key = ev.timeStamp)))
    hear("blur", () => (key = null))
    hear("click", ev => {
      say(moment((ev.detail > 0 ? finger : key) ?? ev.timeStamp))
      finger = key = null
    })
  }
  return () => until.abort()
}
