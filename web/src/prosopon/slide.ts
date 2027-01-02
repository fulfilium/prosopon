// A slider of the view (`Listener::Slide`): an `input[type=range]`, whose knob a finger or a key moves.

/** Says each move of the knob of `e`, and where it rests, to `say` as `Slid::read` reads it, until the returned function is
 *  called. */
export function slid(e: HTMLInputElement, say: (words: string) => void): () => void {
  const until = new AbortController()
  e.addEventListener("input", () => say(`Moves\0${e.value}`), { signal: until.signal })
  e.addEventListener("change", () => say(`Rests\0${e.value}`), { signal: until.signal })
  return () => until.abort()
}
