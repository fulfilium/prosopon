// The classes of the library's parts, which this directory and a page that draws a part by hand write in plain words.
// `components.css` and `viewtree::part` put the same name of the library before each word.

import { LIBRARY } from "../wire/generated/viewtree"

export namespace names {
  // The value of `class` for these words.
  export const of = (words: string): string => words.replace(/\S+/g, `${LIBRARY}$&`)
  // A selector whose classes are the library's.
  export const at = (selector: string): string => selector.replace(/\.(?=[a-z])/g, `.${LIBRARY}`)
}
export default names
