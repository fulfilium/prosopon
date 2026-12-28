// What a control is: the element that takes a press on anything drawn inside it.

// The elements that the browser itself lets a person press or fill, and focus. Some of them can be off.
const NATIVE = "a[href], button, input, textarea, select, summary"

export namespace control {
  export const CONTROL = `${NATIVE}, label, [role=button], [data-intent]`
  export const FOCUSABLE = `:is(${NATIVE}):not(:disabled), [tabindex]:not([tabindex="-1"])`

  // What takes a press on `e`: the control it is in, also one that is off, and `e` itself where there is none, as on a scrim.
  export const takes = (e: Element): Element => e.closest(CONTROL) ?? e
}
export default control
