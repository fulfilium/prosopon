// A film of the view (`components::film`): its picture, and under it a slider over its time and a few presses. The film's
// source is the part's key and its label the props. The place in the film is the browser's: its `video` is the clock, and
// what stands here is read from it. It is held (`held.ts`), so it stands or goes on as the person left it when they come
// back to its place.

import held from "./held"
import type host from "./host"
import names from "./names"
import type painter from "./painter"
import { strokes } from "./press"
import { passed } from "./slide"
import svg from "./svg"

export namespace film {
  // What a view names a film, and the name of its element.
  const KIND = names.of("film")

  // How many films are held out of the page. An estimate for the memory of a phone, at some ten megabytes for each: the
  // file, and the pictures the browser has decoded ahead. A film that the person left before the last 16 starts again from
  // its beginning when they come back to it.
  const MOST = 16

  // The first place. Safari shows no picture of a film that stands at 0 and has not played.
  const START = 0.001

  // A tenth of a second takes nearly half a second at it, and the pictures of a film of 24 a second still follow each other.
  const SLOW = 0.25

  // How far a step looks at a time while no two pictures of the film have been seen: no film for a page has more a second.
  const SHORTEST = 1 / 120

  // The name of a press that looks closely, which a narrow film has only on the whole screen.
  const CLOSELY = "film-closely"

  // What stands on each press, as the path of a picture of 24 by 24.
  const PLAY = "M8 5v14l11-7z"
  const STOP = "M8.5 5v14M15.5 5v14"
  const BACK = "M20 12H4M10 6l-6 6 6 6"
  const ON = "M4 12h16M14 6l6 6-6 6"
  const WHOLE = "M4 9V4h5M15 4h5v5M20 15v5h-5M9 20H4v-5"
  const LESS = "M9 4v5H4M20 9h-5V4M15 20v-5h5M4 15h5v5"

  const drawing = (path: string): SVGElement => {
    const picture = svg("svg", { viewBox: "0 0 24 24", "aria-hidden": "true" })
    picture.append(svg("path", { d: path }))
    return picture
  }

  // A press of the strip: `says` is its name for who does not see it, and `shows` what stands on it.
  const press = (says: string, shows: string | Node, act: () => void, name = ""): HTMLButtonElement => {
    const button = document.createElement("button")
    button.type = "button"
    button.className = names.of(`tap film-press ${name}`.trim())
    button.addEventListener("click", act)
    button.append(shows)
    return (named(button, says), button)
  }

  const named = (button: HTMLButtonElement, says: string): void => {
    button.ariaLabel = button.title = says
  }

  // What the person asked of it. A browser that does otherwise, as on a phone that saves power, is believed.
  type State = "Goes" | "Stands" | "Refused"

  const refused = (label: string): HTMLElement =>
    Object.assign(document.createElement("p"), { className: names.of("film-refused"), textContent: `This film did not load: ${label}` })

  // Made on the first use, because a module that only imports this one may run where there is no page.
  const made = (): host.Parts => {
    const less = matchMedia("(prefers-reduced-motion: reduce)")
    const frame = (): Promise<unknown> => new Promise(requestAnimationFrame)

    class Film extends HTMLElement {
      private state: State = less.matches ? "Stands" : "Goes"
      private readonly video = document.createElement("video")
      private readonly picture = document.createElement("div")
      // Its last picture, which stands under a film that is loaded again.
      private readonly still = document.createElement("canvas")
      private readonly slider = document.createElement("input")
      private readonly strip = document.createElement("div")
      private readonly play = press("", "", () => this.turn())
      private readonly slow = press("Slow", "Slow", () => this.pace(this.video.playbackRate === SLOW ? 1 : SLOW), CLOSELY)
      private readonly whole = press("", "", () => this.fill())
      // Where it stood when what it had loaded was let go.
      private left = START
      // A place that waits for the browser to show the one before it. Of several only the last is gone to, so the picture
      // follows a finger that is faster than the browser finds pictures.
      private wanted: number | null = null
      // The pictures to go forward, or back where it is under 0.
      private owed = 0
      private seeking: "Rests" | "Seeks" = "Rests"
      // The time of the picture on the screen, and the shortest time seen between two.
      private shown = 0
      private gap = Number.POSITIVE_INFINITY
      // Whether the person asked for less motion when it last looked.
      private calm = less.matches
      private present = new AbortController()

      constructor(private readonly source: string) {
        super()
        this.role = "group"
        this.className = names.of("film-box")
        this.picture.className = names.of("film-picture")
        this.picture.append(this.video)

        const { video, slider, strip } = this
        video.muted = video.loop = video.playsInline = true
        video.preload = "auto"
        // A tap gives it the focus, and with it the keys.
        video.tabIndex = -1
        video.addEventListener("click", () => this.turn())
        video.addEventListener("error", () => {
          this.state = "Refused"
          this.present.abort()
          // The whole screen has no way out but the strip's.
          this.popover = null
          if (document.fullscreenElement === this) void document.exitFullscreen()
          this.replaceChildren(refused(this.ariaLabel ?? ""))
        })
        video.addEventListener("loadeddata", () => this.still.remove())
        // The browser stops a film that leaves the page, which is not what the person asked.
        for (const name of ["play", "pause"]) {
          video.addEventListener(name, () => {
            if (this.isConnected && this.state !== "Refused") this.says(video.paused ? "Stands" : "Goes")
          })
        }
        for (const name of ["durationchange", "ratechange"]) video.addEventListener(name, () => this.draw())
        video.addEventListener("seeking", () => this.point())
        const watch = (_: number, { mediaTime }: VideoFrameCallbackMetadata): void => {
          // Two places that a finger asked for may have pictures between them.
          if (!video.paused) this.learn(mediaTime - this.shown)
          this.shown = mediaTime
          this.point()
          video.requestVideoFrameCallback(watch)
        }
        video.requestVideoFrameCallback(watch)

        slider.type = "range"
        slider.className = names.of("tap slide")
        slider.ariaLabel = "Place in the film"
        slider.min = "0"
        slider.step = "any"
        slider.addEventListener("input", () => this.to(slider.valueAsNumber))
        passed(slider, () => {
          const [state, at] = [this.state, this.place()]
          return () => {
            this.to(at)
            if (state === "Goes") this.go()
          }
        })
        // The browser's own step of a slider is a hundredth of its length.
        slider.addEventListener("keydown", ev => {
          if (!ev.altKey && !ev.ctrlKey && !ev.metaKey && this.hears(ev.key, ev.repeat)) ev.preventDefault()
        })

        strip.className = names.of("film-strip")
        strip.append(this.play, slider, press("One picture back", drawing(BACK), () => this.step(-1), CLOSELY), press("One picture forward", drawing(ON), () => this.step(1), CLOSELY), this.slow, this.whole)
        this.addEventListener("toggle", () => {
          if (!this.matches(":popover-open")) this.popover = null
          this.draw()
        })
        this.addEventListener("fullscreenchange", () => this.draw())
        this.append(this.picture, strip)
        this.draw()
      }

      // Says whether it can be shown: one that did not load is made again.
      named(label: string): boolean {
        this.ariaLabel = label
        return this.state !== "Refused"
      }

      connectedCallback(): void {
        if (this.state === "Refused") return
        if (!this.video.hasAttribute("src")) this.video.src = `${this.source}#t=${this.left}`
        this.present = new AbortController()
        less.addEventListener("change", () => this.calms(), this.present)
        this.calms()
        // A stroke's words are its moment, whether it is a repeat, whether Control is held, and its name.
        this.present.signal.addEventListener("abort", strokes(this, words => {
          const [, again, control, name = ""] = words.split("\0")
          return this.contains(document.activeElement) && control === "" && this.hears(name, again !== "")
        }))
        if (this.state === "Goes") this.go()
        else this.draw()
      }

      // A person who asks for less motion stops it, also while it is out of the page, and may let it go again.
      private calms(): void {
        if (less.matches && !this.calm) this.stop()
        this.calm = less.matches
      }

      // The browser stops a film that leaves the page, but goes on loading it unless it has the whole.
      disconnectedCallback(): void {
        this.present.abort()
        this.popover = null
        queueMicrotask(() => {
          if (!this.isConnected && this.video.networkState !== HTMLMediaElement.NETWORK_IDLE) this.empty()
        })
      }

      // Lets go of what is loaded. The last picture stands, also in a sheet that is still on its way out.
      empty(): void {
        const { video, still } = this
        if (video.readyState >= HTMLMediaElement.HAVE_CURRENT_DATA) {
          this.left = this.place()
          Object.assign(still, { width: video.videoWidth, height: video.videoHeight })
          still.getContext("2d")?.drawImage(video, 0, 0)
          this.picture.prepend(still)
        }
        this.rest()
        video.removeAttribute("src")
        video.load()
      }

      // Whether it has a length and a place to go to.
      private loaded(): boolean {
        return this.video.readyState >= HTMLMediaElement.HAVE_METADATA
      }

      private place(): number {
        return this.wanted ?? (this.loaded() ? this.video.currentTime : this.left)
      }

      // Nothing is on its way any more.
      private rest(): void {
        this.wanted = null
        this.owed = 0
      }

      private says(state: State): void {
        this.state = state
        this.draw()
      }

      private go(): void {
        if (this.wanted !== null) this.video.currentTime = this.wanted
        this.rest()
        this.says("Goes")
        // A browser that lets no film start by itself leaves it to the person's press.
        this.video.play().catch((e: DOMException) => (e.name === "NotAllowedError" ? this.says("Stands") : undefined))
      }

      private stop(): void {
        this.says("Stands")
        this.video.pause()
      }

      private turn(): void {
        if (this.state === "Goes") this.stop()
        else this.go()
      }

      // `load` puts the rate back to the default one.
      private pace(rate: number): void {
        this.video.defaultPlaybackRate = this.video.playbackRate = rate
      }

      private to(at: number): void {
        this.stop()
        this.owed = 0
        this.wanted = at
        void this.seek()
      }

      private step(by: 1 | -1): void {
        if (!this.loaded()) return
        this.stop()
        this.owed += by
        void this.seek()
      }

      // Goes to what is asked for, one place after another, until nothing is.
      private async seek(): Promise<void> {
        if (this.seeking === "Seeks") return
        this.seeking = "Seeks"
        while (this.loaded() && (this.wanted !== null || this.owed !== 0)) {
          if (this.wanted !== null) {
            const at = this.wanted
            this.wanted = null
            await this.show(at)
          } else {
            const by = Math.sign(this.owed)
            this.owed -= by
            await this.next(by)
          }
        }
        this.seeking = "Rests"
      }

      // Shows the picture after the one on the screen, or the one before it. The browser does not say when a picture ends, so
      // the way forward is looked for until the picture is another. The place is in the middle of the picture, where that is
      // known, because at its edge a browser may round to the one beside it.
      private async next(by: number): Promise<void> {
        const from = this.shown
        const gap = Number.isFinite(this.gap) ? this.gap : SHORTEST
        if (by < 0) return this.show(Math.max(START, from - gap / 2))
        for (let at = from + 1.5 * gap; this.loaded() && this.shown === from && this.state === "Stands" && this.wanted === null; at += gap) {
          await this.show(Math.min(at, this.video.duration))
          if (at >= this.video.duration) return
        }
        this.learn(this.shown - from)
      }

      private learn(gap: number): void {
        if (gap > 0) this.gap = Math.min(this.gap, gap)
      }

      private async show(at: number): Promise<void> {
        const { video } = this
        const until = new AbortController()
        const over = new Promise(done => ["seeked", "emptied", "error"].forEach(name => video.addEventListener(name, done, { signal: until.signal })))
        video.currentTime = at
        await over
        until.abort()
        // The browser tells the picture's time with the frame that shows it.
        await frame()
        await frame()
      }

      // Whether it takes the key. A held Space stops or starts the film once.
      private hears(key: string, again: boolean): boolean {
        // A held arrow asks for its next picture when it has the last, so the film stops with the key.
        if (key === "ArrowLeft" || key === "ArrowRight") return ((again && this.owed !== 0) || this.step(key === "ArrowLeft" ? -1 : 1), true)
        if (key === " ") return (again || this.turn(), true)
        if (key === "Escape" && this.matches(":popover-open")) return (this.hidePopover(), true)
        return false
      }

      private fill(): void {
        if (document.fullscreenElement === this) void document.exitFullscreen()
        else if (this.matches(":popover-open")) this.hidePopover()
        else if (document.fullscreenEnabled) this.requestFullscreen().catch(() => this.isConnected && this.cover())
        else this.cover()
      }

      // An iPhone gives its whole screen to no part of a page, and a frame may not be let to. There it fills the window.
      private cover(): void {
        this.popover = "auto"
        this.showPopover()
      }

      private draw(): void {
        const { video, slider, play, slow, whole } = this
        const goes = this.state === "Goes"
        named(play, goes ? "Stop" : "Play")
        play.replaceChildren(drawing(goes ? STOP : PLAY))
        slow.ariaPressed = String(video.playbackRate === SLOW)
        const full = this.matches(":fullscreen, :popover-open")
        named(whole, full ? "Leave the whole screen" : "Whole screen")
        whole.replaceChildren(drawing(full ? LESS : WHOLE))
        slider.disabled = !this.loaded()
        if (!slider.disabled) slider.max = String(video.duration)
        this.point()
      }

      // The knob at the place of the film. A screen reader says the place of a film that stands, and not each of one that goes.
      private point(): void {
        const { video, slider } = this
        // A knob that a finger is on stands still, and the finger's first move of it stops the film.
        if (this.state === "Goes" && slider.matches(":active")) return
        slider.valueAsNumber = this.place()
        slider.ariaValueText = slider.disabled ? "Loading" : this.state === "Goes" ? "Playing" : `${this.place().toFixed(2)} of ${video.duration.toFixed(2)} seconds`
      }
    }
    customElements.define(KIND, Film)

    return held(
      {
        draw: (_, source, label) => {
          const drawn = new Film(source)
          drawn.named(label)
          return drawn
        },
        refresh: (node, _kind, _source, label) => (node as Film).named(label),
        gone: node => (node as Film).empty(),
      },
      MOST,
    )
  }

  // A film from anywhere but the application itself is refused, as an image is.
  const elsewhere: host.Parts = { draw: (_, __, label) => refused(label), refresh: () => false, gone: () => {} }

  let films: host.Parts | undefined

  // The parts of a page with the library's film among them. All the pages of a document share the films that are held.
  export const among = (parts: host.Parts, owns: painter.Door["owns"]): host.Parts => {
    const of = (kind: string, source: string): host.Parts => (kind !== KIND ? parts : owns(source) ? (films ??= made()) : elsewhere)
    return {
      draw: (kind, key, props) => of(kind, key).draw(kind, key, props),
      refresh: (node, kind, key, props) => of(kind, key).refresh(node, kind, key, props),
      gone: (node, kind, key) => of(kind, key).gone(node, kind, key),
    }
  }
}
export default film
