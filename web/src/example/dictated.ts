// The kitchen of the Answers page (`crates/prosopon-example/src/answers.rs`), which writes an answer a word at a time, as
// a server would over `sources.open`.

import type { Input, Sub } from "../wire/generated/prosopon"
import type { Handle } from "../wire/generated/viewtree"

export type Written = Extract<Sub<never, never>, { readonly type: "Stream" }>
type Piece = { readonly type: "More"; readonly words: string } | { readonly type: "End" }
type Heard = Extract<Input<never, Handle, Handle, Handle>, { readonly type: "Heard" | "Lost" }>
type Writer = { readonly says: (piece: Piece) => void; readonly lost: () => void }

const ANSWER = "Yes. Take 250 ml of it, and warm it slowly, because oat milk catches sooner than cow’s milk does. Stir until the oats are soft, and put the pears on top."

// `held` writes nothing until the scene does, through `window.writers`, which holds the answers in the order they were asked for.
export const dictated = (held: boolean) => {
  const writers: Writer[] = []
  Object.assign(window, { writers })
  return (ask: Handle, send: (input: Heard) => void): (() => void) => {
    const writer: Writer = {
      says: piece => send({ type: "Heard", ask, frame: JSON.stringify(piece), id: "", at: null, whose: "Outside" }),
      lost: () => send({ type: "Lost", ask }),
    }
    if (held) {
      writers.push(writer)
      return () => {}
    }
    const words = ANSWER.split(/(?<= )/)
    const timer = setInterval(() => {
      const next = words.shift()
      writer.says(next === undefined ? { type: "End" } : { type: "More", words: next })
    }, 120)
    return () => clearInterval(timer)
  }
}
