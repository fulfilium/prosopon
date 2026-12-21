// A press on a control that moved in the last 500 ms is the person's second aim at what stood there before, so it is no press.

export namespace stay {
  export const WINDOW_MS = 500

  // Where a row stood when the list closed up over it, and when: what is at or below `top` moves up once the row leaves.
  export type Moved = { readonly at: number; readonly top: number }

  export type Press = { readonly at: number; readonly top: number }

  export const drops = (moved: Moved | null, press: Press): boolean => moved !== null && press.at - moved.at < WINDOW_MS && press.top >= moved.top

  export type Spec = {
    // The controls a press can land on.
    readonly controls: string
    // The element whose top marks where the list closes up once this control is pressed, or none when the press moves nothing.
    readonly marks: (control: Element) => Element | null
  }

  // Keys are not guarded: focus does not move under a finger, and a keyboard's click has no detail.
  export const install = (spec: Spec): void => {
    let moved: Moved | null = null
    document.addEventListener(
      "click",
      ev => {
        const control = ev.target instanceof Element ? ev.target.closest(spec.controls) : null
        if (control === null || ev.detail === 0) return
        if (drops(moved, { at: ev.timeStamp, top: control.getBoundingClientRect().top })) return void (ev.stopImmediatePropagation(), ev.preventDefault())
        const mark = spec.marks(control)
        if (mark !== null) moved = { at: ev.timeStamp, top: mark.getBoundingClientRect().top }
      },
      { capture: true },
    )
  }
}
export default stay
