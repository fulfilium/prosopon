// The pull on a sheet's grabber: the sheet follows the finger down, and letting go shuts it or gives it back. The page
// hears only that it is to shut, as from a tap on the scrim. `components.css` reads `--pulled`, the share of the sheet's
// height that it is down.

import names from "./names"
import { fingers } from "./press"

export namespace pull {
  // How far the finger is down from where it began, and how fast it was going down when it let go, in points per ms.
  export type Let = { readonly by: number; readonly speed: number }

  // Past this share of its height a sheet goes when it is let go.
  const FAR = 0.4
  // A flick this fast shuts from anywhere.
  const FAST = 0.5
  // A finger that moved less than this tapped.
  const SLOP = 4
  const GRABBER = names.at(".sheet > .grabber")

  export const pulled = (by: number, height: number): number => (height <= 0 ? 0 : Math.min(1, Math.max(0, by / height)))

  export const shuts = (let_: Let, height: number): boolean => let_.by > SLOP && (let_.speed >= FAST || pulled(let_.by, height) >= FAR)

  // `shut` is asked for the sheet's layer, and draws what the page answers before it returns.
  export const install = (shut: () => void): void => {
    // Whether the press that ends was a pull, whose click is no tap.
    let was = false

    // Whether a pull is under way.
    let pulling = false

    fingers(target => target.closest(GRABBER), ({ region: grabber, event, clientY: from_, stamp }) => {
      const sheet = grabber.parentElement
      const layer = grabber.closest<HTMLElement>(names.at(".sheet-layer"))
      // A second finger ends nothing that the first began.
      if (pulling || !(sheet instanceof HTMLElement) || !layer) return null
      // A new press, whose click is a tap until it has pulled; only the first finger pulls.
      was = false
      if (!event.isPrimary) return null
      pulling = true
      const until = new AbortController()
      let [y, ms, speed] = [from_, stamp, 0]
      // A sheet that still enters is caught where it is.
      const from = new DOMMatrix(getComputedStyle(sheet).transform).f
      const stand = (by: number): void => {
        layer.classList.add(names.of("pulled"))
        layer.style.setProperty("--pulled", String(pulled(from + by, sheet.offsetHeight)))
      }
      stand(0)
      // Else the browser takes a flick for a scroll that runs on, and the next tap only stops that.
      grabber.addEventListener("touchmove", ev => ev.preventDefault(), { signal: until.signal, passive: false })
      const back = (): void => {
        layer.classList.remove(names.of("pulled"))
        layer.style.removeProperty("--pulled")
      }
      // The page may take the sheet away under the finger, and the pull goes with it.
      const leaving = (): boolean => layer.classList.contains(names.of("leaving"))
      return {
        move: at => {
          if (leaving()) return
          const by = at.clientY - from_
          if (Math.abs(by) > SLOP) was = true
          if (!was) return
          if (at.stamp > ms) speed = (at.clientY - y) / (at.stamp - ms)
          ;[y, ms] = [at.clientY, at.stamp]
          stand(by)
        },
        end: (how, at) => {
          pulling = false
          until.abort()
          if (leaving()) return
          if (how === "Lost") return back()
          // A finger that stopped before it let go flicked nothing.
          const still = at.stamp - ms > 80
          if (shuts({ by: at.clientY - from_, speed: still ? 0 : speed }, sheet.offsetHeight)) shut()
          // The page may keep the sheet; one that left goes on from where the finger left it.
          if (!leaving()) back()
        },
      }
    })
    document.addEventListener("click", ev => {
      // A key's click and a screen reader's have no `detail`, and end no pull.
      if ((!was || ev.detail === 0) && ev.target instanceof Element && ev.target.closest(GRABBER) !== null) shut()
    })
  }
}
export default pull
