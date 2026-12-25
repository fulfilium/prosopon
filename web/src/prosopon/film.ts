// A film of the view (`components::film`), as an element that starts it, stops it and says when it cannot load. The
// film's source is the part's key and its label the props. It is held (`held.ts`), so it goes on when the person comes
// back to its place.

import held from "./held"
import type host from "./host"
import names from "./names"
import type painter from "./painter"

export namespace film {
  // What a view names a film, and the name of its element.
  const KIND = names.of("film")

  // How many films are held out of the page. An estimate for the memory of a phone, at some ten megabytes for each: the
  // file, and the pictures the browser has decoded ahead. A film that the person left before the last 16 starts again from
  // its beginning when they come back to it.
  const MOST = 16

  // `Starts` by itself, unless the person asked for less motion. A `Pressed` one runs for everybody.
  type State = "Starts" | "Pressed" | "Refused"

  const refused = (label: string): HTMLElement =>
    Object.assign(document.createElement("p"), { className: names.of("film-refused"), textContent: `This film did not load: ${label}` })

  // Made on the first use, because a module that only imports this one may run where there is no page.
  const made = (): host.Parts => {
    const less = matchMedia("(prefers-reduced-motion: reduce)")

    class Film extends HTMLElement {
      private state: State = "Starts"
      private readonly video = document.createElement("video")
      private readonly press = document.createElement("button")
      // Its last picture, which stands under a film that is loaded again.
      private readonly still = document.createElement("canvas")
      // Safari shows no picture of a film that stands at 0 and has not played.
      private at = 0.001
      private present = new AbortController()

      constructor(private readonly source: string) {
        super()
        this.video.muted = this.video.loop = this.video.playsInline = true
        this.video.preload = "auto"
        // It takes the focus from the press that goes.
        this.video.tabIndex = -1
        this.video.addEventListener("error", () => {
          this.state = "Refused"
          this.replaceChildren(refused(this.video.ariaLabel ?? ""))
        })
        this.video.addEventListener("loadeddata", () => this.still.remove())
        this.press.type = "button"
        this.press.className = names.of("tap button film-press")
        this.press.textContent = "Play"
        this.press.addEventListener("click", () => {
          this.state = "Pressed"
          this.video.focus({ preventScroll: true })
          this.go()
        })
      }

      // Says whether it can be shown: one that did not load is made again.
      says(label: string): boolean {
        this.video.ariaLabel = label
        this.press.ariaLabel = `Play: ${label}`
        return this.state !== "Refused"
      }

      connectedCallback(): void {
        if (this.state === "Refused") return
        if (!this.video.hasAttribute("src")) this.video.src = `${this.source}#t=${this.at}`
        if (!this.video.isConnected) this.append(this.video)
        this.present = new AbortController()
        less.addEventListener("change", () => this.go(), { signal: this.present.signal })
        this.go()
      }

      // The browser stops a film that leaves the page, but goes on loading it unless it has the whole.
      disconnectedCallback(): void {
        this.present.abort()
        queueMicrotask(() => {
          if (!this.isConnected && this.video.networkState !== HTMLMediaElement.NETWORK_IDLE) this.empty()
        })
      }

      // Lets go of what is loaded. The last picture stands, also in a sheet that is still on its way out.
      empty(): void {
        if (this.video.readyState >= HTMLMediaElement.HAVE_CURRENT_DATA) {
          this.at = this.video.currentTime
          Object.assign(this.still, { width: this.video.videoWidth, height: this.video.videoHeight })
          this.still.getContext("2d")?.drawImage(this.video, 0, 0)
          this.prepend(this.still)
        }
        this.video.removeAttribute("src")
        this.video.load()
      }

      private go(): void {
        if (this.state === "Refused") return
        if (this.state === "Starts" && less.matches) {
          this.video.pause()
          return this.append(this.press)
        }
        this.press.remove()
        // A browser that lets no film start by itself, as on a phone that saves power, leaves it to the person's press.
        this.video.play().catch((e: DOMException) => (e.name === "NotAllowedError" ? this.append(this.press) : undefined))
      }
    }
    customElements.define(KIND, Film)

    return held(
      {
        draw: (_, source, label) => {
          const drawn = new Film(source)
          drawn.says(label)
          return drawn
        },
        refresh: (node, _kind, _source, label) => (node as Film).says(label),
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
