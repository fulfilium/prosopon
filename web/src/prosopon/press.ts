// The fingers on the page, each from its landing to its end. A button's act with its time: the instant at which it acts.
// `press` acts at the click, as any button, and says the click's instant; `down` acts as the finger comes down, and says
// that instant. And the keys pressed anywhere on the page.

import control from "./control"
import layers from "./layers"
import scroll from "./scroll"
import stay from "./stay"

export type PressOn = "press" | "down"

const activates = (ev: KeyboardEvent): boolean => ev.key === "Enter" || ev.key === " "

// What the browser clicks as Enter goes down, and again at each repeat of a held one. A link keeps the browser's own.
const ENTERED = "button, summary, input:is([type=button], [type=submit], [type=reset], [type=file], [type=image])"

// The wall clock's milliseconds at an event, from how long ago it was: `timeStamp` alone counts from the page's start on
// a clock that a sleeping device may stop.
const moment = (stamp: number): number => Math.round(Date.now() - (performance.now() - stamp))

// What is left of the press that acted as it began: its click, or its key coming up, and the key's repeats, which `to`
// hears where it is an element that hears strokes and is still asked. The rest does nothing, whatever stands there by then, so it is heard
// here and not on the button, which the act may have redrawn or removed.
const spent: { click: boolean; key: { readonly name: string; readonly chord: boolean; readonly to: Element | null } | null } = { click: false, key: null }
// The landings that a button acted at: such a finger presses nothing more.
const acted = new WeakSet<PointerEvent>()

/** Where a finger is: CSS px from the corner that its region's box had as it landed, and in the window, and when: by the
 *  wall clock, and by the page's own, which tells the time between two to a fraction of a ms. */
export type Place = { readonly x: number; readonly y: number; readonly clientX: number; readonly clientY: number; readonly moment: number; readonly stamp: number }
/** A finger that lifted, or one that was lost: the browser took it, its region left the page, or the window lost the focus. */
export type Ended = "Lifted" | "Lost"
/** What hears a finger after its landing: where it is while it is down, and once how it ended. */
export type Drag = { readonly move?: (at: Place) => void; readonly end: (how: Ended, at: Place) => void }
/** A finger as it lands. No two have one `id`. `wide` and `high` are the region's box. */
export type Landing = Place & { readonly id: number; readonly region: Element; readonly wide: number; readonly high: number; readonly event: PointerEvent }

let landings = 0

// Every finger that lands where `of` finds a region is given to `land`, and what it gives back hears the finger's moves
// and exactly one end. A mouse is a finger by its main button. With `hold` the region keeps the pointer, also off its box.
function contacts(of: (target: Element) => Element | null, land: (finger: Landing) => Drag | null, hold: boolean): () => void {
  // By the browser's pointer, which it may give to a later finger.
  const down = new Map<number, { readonly region: Element; readonly end: (how: Ended, ev?: PointerEvent) => void }>()
  const lose = (which: (region: Element) => boolean): void => {
    for (const f of [...down.values()]) if (which(f.region)) f.end("Lost")
  }
  // A finger that rests says nothing while its region leaves.
  const left = new MutationObserver(() => lose(region => !region.isConnected))
  const until = new AbortController()
  addEventListener("blur", () => lose(() => true), { signal: until.signal })
  addEventListener("pointerdown", first => {
    const target = first.target
    if (first.button !== 0 || !(target instanceof Element)) return
    const region = of(target)
    if (region === null) return
    down.get(first.pointerId)?.end("Lost")
    const box = region.getBoundingClientRect()
    const place = (ev: PointerEvent): Place =>
      ({ x: Math.round(ev.clientX - box.left), y: Math.round(ev.clientY - box.top), clientX: ev.clientX, clientY: ev.clientY, moment: moment(ev.timeStamp), stamp: ev.timeStamp })
    let last = place(first)
    let drag: Drag | null = null
    let ended: Ended | null = null
    let seen: Event = first
    const heard = new AbortController()
    const finger = {
      region,
      end: (how: Ended, ev?: PointerEvent): void => {
        if (down.get(first.pointerId) !== finger) return
        down.delete(first.pointerId)
        heard.abort()
        if (down.size === 0) left.disconnect()
        last = ev === undefined ? { ...last, moment: Date.now(), stamp: performance.now() } : place(ev)
        ended = how
        drag?.end(how, last)
      },
    }
    const hear = (ev: Event): void => {
      const p = ev as PointerEvent
      if (p.pointerId !== first.pointerId || p === seen) return
      seen = p
      // A mouse's main button let go while it holds another is said as a move.
      if (p.type === "pointerup" || (p.type === "pointermove" && p.button === 0 && (p.buttons & 1) === 0)) finger.end("Lifted", p)
      else if (p.type === "pointermove") drag?.move?.((last = place(p)))
      else finger.end("Lost", p)
    }
    // Also on what it landed on: the browser goes on telling a touch there when that has left the page.
    for (const name of ["pointermove", "pointerup", "pointercancel"]) {
      addEventListener(name, hear, { capture: true, signal: heard.signal })
      target.addEventListener(name, hear, { signal: heard.signal })
    }
    down.set(first.pointerId, finger)
    left.observe(document, { childList: true, subtree: true })
    drag = land({ ...last, id: ++landings, region, wide: Math.round(box.width), high: Math.round(box.height), event: first })
    if (drag === null) finger.end("Lost")
    // It ended while it was landing.
    else if (ended !== null) drag.end(ended, last)
    else if (hold) {
      region.setPointerCapture(first.pointerId)
      // Also what the child it landed on loses bubbles here.
      region.addEventListener("lostpointercapture", ev => void (ev.target === region && hear(new PointerEvent("pointercancel", ev as PointerEvent))), { signal: heard.signal })
      // A long touch opens no menu.
      region.addEventListener("contextmenu", ev => ev.preventDefault(), { signal: heard.signal })
    }
  }, { capture: true, signal: until.signal })
  return () => {
    until.abort()
    // Who stops may be in the middle of drawing, and what hears an end draws.
    queueMicrotask(() => lose(() => true))
  }
}

/** Gives each finger that lands where `region` finds one to `land`, whose answer hears it until it ends, which it does
 *  exactly once; with null the finger is left alone. The region keeps the pointer. Until the returned function is called,
 *  which loses the fingers that are down. */
export function fingers(region: (target: Element) => Element | null, land: (finger: Landing) => Drag | null): () => void {
  listen()
  return contacts(region, land, true)
}

// A press at the release of a finger that shared the screen with another: the browser makes no click for such a finger, so
// one is made here when it lifts inside the control that it landed on. A finger that had the screen to itself has the
// browser's own click.
function presses(): void {
  type Press = { readonly at: Element; shared: boolean }
  const down = new Set<Press>()
  // A control looks pressed while any finger is on it; `:active` is one finger's.
  const look = (at: Element): void => void at.toggleAttribute("data-pressed", !at.matches(":disabled") && [...down].some(p => p.shared && p.at === at))
  contacts(control.takes, finger => {
    const { region: at, event } = finger
    const press: Press = { at, shared: !event.isPrimary || down.size > 0 }
    for (const other of down) (other.shared = true), look(other.at)
    down.add(press)
    look(at)
    return {
      end: (how, { clientX, clientY }) => {
        down.delete(press)
        if (!press.shared) return
        look(at)
        // A link is the browser's, and a field is not pressed.
        if (how === "Lost" || acted.has(event) || at.closest("a[href]") !== null || at.matches(":read-write, select")) return
        if (!at.contains(document.elementFromPoint(clientX, clientY))) return
        // A click that the browser makes of it all the same is dropped.
        if (event.isPrimary) spent.click = true
        const { pointerId, pointerType } = event
        const on = event.target instanceof Element && at.contains(event.target) ? event.target : at
        // After the pointer's own listeners, as the browser's click is.
        setTimeout(() => {
          if (at.matches(":disabled")) return
          on.dispatchEvent(new PointerEvent("click", { bubbles: true, cancelable: true, composed: true, view: window, detail: 1, clientX, clientY, pointerId, pointerType }))
        })
      },
    }
  }, false)
}

let listening = false

/** Hears the whole page's fingers and held keys, once; a page that has buttons calls it before anyone presses one. */
export function listen(): void {
  if (listening) return
  listening = true
  // First, so that a finger on what has only just come to stand there is dropped before it is heard here.
  stay.listen()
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
  // A held key presses once.
  addEventListener("keydown", ev => void (ev.repeat && ev.key === "Enter" && ev.target instanceof Element && ev.target.matches(ENTERED) && ev.preventDefault()), true)
  presses()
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

// Whether an element is on the screen. One with `display: contents` has no box, and shows where its parent does.
const shows = (e: Element): boolean =>
  getComputedStyle(e).display === "contents" ? e.parentElement !== null && shows(e.parentElement) : e.checkVisibility({ visibilityProperty: true })

// Whether an element stands in a tile of a desktop whose page is not in focus, which the desktop marks (`tiles.ts`).
const behind = (e: Element): boolean => scroll.tileOf(e)?.hasAttribute("data-focus") === false

// Who hears a stroke, in the order they are asked: what the focus is in, from the inside out, and then the others in the
// document's order. Nothing under the layer on top hears it, and nothing in a tile whose page is not in focus.
const asked = (): readonly Element[] => {
  // The last layer that shows is the one on top: a tile that is behind keeps its sheet, hidden.
  const over = [...document.querySelectorAll<HTMLElement>("[data-layer]")].filter(e => e.checkVisibility()).at(-1)
  const parts = over === undefined ? [document.documentElement] : layers.free(over)
  const all = [...hearers.keys()]
    .filter(e => parts.some(part => part.contains(e)) && shows(e) && e.closest("[inert]") === null)
    .sort((a, b) => (a.compareDocumentPosition(b) & Node.DOCUMENT_POSITION_FOLLOWING ? -1 : 1))
  const open = all.filter(e => !behind(e))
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
  listen()
  // A finger's focus and a keyboard's differ only as the focus comes: a key that follows makes either one visible.
  let reached: Element | null = null
  const came = (at: Element | null): void => {
    reached = at?.matches(":focus-visible") === true ? at : null
    // Such a control's Space is the page's (`theirs`), but the browser would ring it at the next key: the mark takes the
    // ring off.
    if (at !== reached && at?.matches(control.CONTROL) === true && !at.matches(":read-write, select, input[type=range], input[type=radio]"))
      at.setAttribute("data-quiet", "")
  }
  // What had the focus before the page heard strokes came too.
  came(document.activeElement)
  addEventListener("focusin", ev => came(ev.target instanceof Element ? ev.target : null), true)
  addEventListener("focusout", ev => void (ev.target instanceof Element && ev.target.removeAttribute("data-quiet")), true)
  // A key held since before this page heard it means nothing.
  const meant = (ev: KeyboardEvent): boolean => !ev.repeat && !browsers(ev)
  const give = (ev: KeyboardEvent): void => {
    const words = struck(ev)
    const took = asked().find(e => hearers.get(e)?.(words))
    if (took === undefined) {
      // The browser presses the focused control with it after all, so the ring says which.
      if (activates(ev)) document.activeElement?.removeAttribute("data-quiet")
      return
    }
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

/** Says each finger that lands on `e` to `say` as `Finger::read` reads it, until the returned function is called. A
 *  control inside `e` keeps its own fingers, and so does a region inside it that hears its own. */
export function touched(e: Element, say: (words: string) => void): () => void {
  e.setAttribute("data-fingers", "")
  const takes = (target: Element): boolean => {
    const taker = control.takes(target)
    return target.closest("[data-fingers]") === e && (taker === e || taker === target || !e.contains(taker))
  }
  const stop = fingers(target => (takes(target) ? e : null), ({ id, wide, high, ...landed }) => {
    const tell = (phase: string, at: Place): void => say([id, phase, at.x, at.y, wide, high, at.moment].join("\0"))
    tell("Landed", landed)
    return { move: at => tell("Moved", at), end: (how, at) => tell(how, at) }
  })
  return () => (e.removeAttribute("data-fingers"), stop())
}

/** Says each press of `e` to `say` with its moment, until the returned function is called. */
export function pressed(e: Element, on: PressOn, say: (moment: number) => void): () => void {
  const until = new AbortController()
  const hear = <K extends keyof HTMLElementEventMap>(name: K, f: (ev: HTMLElementEventMap[K]) => void): void =>
    e.addEventListener(name, f as EventListener, { signal: until.signal })

  listen()
  if (on === "down") {
    // Each finger that lands presses; a mouse by its main button.
    hear("pointerdown", ev => {
      if (ev.button !== 0 || e.matches(":disabled")) return
      // Only the first finger makes a click.
      if (ev.isPrimary) spent.click = true
      acted.add(ev)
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
