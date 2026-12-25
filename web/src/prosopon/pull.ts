// The pull on a sheet's grabber: the sheet follows the finger down, and letting go shuts it or gives it back. The page
// hears only that it is to shut, as from a tap on the scrim. `components.css` reads `--pulled`, the share of the sheet's
// height that it is down.

import names from "./names"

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

    document.addEventListener("pointerdown", down => {
      const grabber = down.target instanceof Element ? down.target.closest<HTMLElement>(GRABBER) : null
      const sheet = grabber?.parentElement
      const layer = grabber?.closest<HTMLElement>(names.at(".sheet-layer"))
      // A second finger ends nothing that the first began.
      if (!down.isPrimary) return
      was = false
      if (!grabber || !sheet || !layer || down.button !== 0) return
      const until = new AbortController()
      const { signal } = until
      let [y, ms, speed] = [down.clientY, down.timeStamp, 0]
      // A sheet that still enters is caught where it is.
      const from = new DOMMatrix(getComputedStyle(sheet).transform).f
      const stand = (by: number): void => {
        layer.classList.add(names.of("pulled"))
        layer.style.setProperty("--pulled", String(pulled(from + by, sheet.offsetHeight)))
      }
      stand(0)
      grabber.setPointerCapture(down.pointerId)
      // Else the browser takes a flick for a scroll that runs on, and the next tap only stops that.
      grabber.addEventListener("touchmove", ev => ev.preventDefault(), { signal, passive: false })
      const back = (): void => {
        until.abort()
        layer.classList.remove(names.of("pulled"))
        layer.style.removeProperty("--pulled")
      }
      const on = (name: "pointermove" | "pointerup" | "pointercancel", hear: (ev: PointerEvent) => void): void =>
        document.addEventListener(name, ev => {
          // The page may take the sheet away under the finger, and the pull goes with it.
          if (layer.classList.contains(names.of("leaving"))) until.abort()
          else if (ev.pointerId === down.pointerId) hear(ev)
        }, { signal })
      on("pointermove", ev => {
        const by = ev.clientY - down.clientY
        if (Math.abs(by) > SLOP) was = true
        if (!was) return
        if (ev.timeStamp > ms) speed = (ev.clientY - y) / (ev.timeStamp - ms)
        ;[y, ms] = [ev.clientY, ev.timeStamp]
        stand(by)
      })
      on("pointercancel", back)
      on("pointerup", ev => {
        // A finger that stopped before it let go flicked nothing.
        const still = ev.timeStamp - ms > 80
        until.abort()
        if (shuts({ by: ev.clientY - down.clientY, speed: still ? 0 : speed }, sheet.offsetHeight)) shut()
        // The page may keep the sheet; one that left goes on from where the finger left it.
        if (!layer.classList.contains(names.of("leaving"))) back()
      })
    })
    document.addEventListener("click", ev => {
      if (!was && ev.target instanceof Element && ev.target.closest(GRABBER) !== null) shut()
    })
  }
}
export default pull
