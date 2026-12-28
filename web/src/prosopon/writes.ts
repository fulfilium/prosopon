// The writes the person made in this tab, by the object each one became. A tab may show several pages, and a reading any of
// them hears may speak of a write made on another, so the names are the tab's: every page is told each of them, and a
// request may carry them to a box whose answers say which of them their state holds. An object is named as an `At`
// names it, in lowercase hex.

export namespace writes {
  // How many names are kept; the box has answered for an older one long since.
  const KEPT = 64

  let names: readonly string[] = []
  const pages = new Set<(object: string) => void>()

  // The names, oldest first.
  export const recent = (): readonly string[] => names

  export const wrote = (object: string & { readonly written?: never }): void => {
    names = [...names.filter(n => n !== object), object].slice(-KEPT)
    pages.forEach(told => told(object))
  }

  // Tells `told` each name from the ones already kept on, until the answer is called.
  export const hear = (told: (object: string) => void): (() => void) => {
    names.forEach(told)
    pages.add(told)
    return () => void pages.delete(told)
  }
}
export default writes
