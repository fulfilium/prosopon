// Where the focus is and where it goes back to: the keyboard is never left somewhere the eye is not.

const FOCUSABLE = [
  "a[href]",
  "button:not([disabled])",
  "input:not([disabled])",
  "textarea:not([disabled])",
  "select:not([disabled])",
  '[tabindex]:not([tabindex="-1"])',
].join(", ")

export namespace focus {
  // What of `root`, itself included, takes the focus, in tab order: neither what is not drawn nor what is inert.
  export const focusables = (root: HTMLElement): HTMLElement[] =>
    [root, ...root.querySelectorAll<HTMLElement>(FOCUSABLE)].filter(node => node.matches(FOCUSABLE) && node.closest("[inert]") === null && node.checkVisibility())

  // Focus the new page's heading, so a screen reader announces it. `tabindex="-1"` and `preventScroll` keep Tab and scroll out of it.
  export const heading = (view: HTMLElement): void => {
    const node = view.querySelector<HTMLElement>("h1") ?? view
    // Focusable only while it holds the focus, so a heading that was never focused draws as one never focused.
    if (!node.hasAttribute("tabindex")) {
      node.setAttribute("tabindex", "-1")
      node.addEventListener("blur", () => node.removeAttribute("tabindex"), { once: true })
    }
    node.focus({ preventScroll: true })
  }
}
export default focus
