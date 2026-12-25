// A page's program as its host holds it: drawn, hidden, or let go. A hidden program keeps running so its model is
// current, and no reading builds its view until it is drawn again; its screen asks wait, and a move of the address is
// dropped, since the person is reading another page; a program let go keeps running until each write has answered,
// because a write in flight is the person's, and a refusal is then a toast whatever page is on screen.

import type { Verdict, Verdicts } from "../wire/generated/viewtree"

export namespace drain {
  // `owed`: how many writes are not yet answered.
  export type State =
    | { readonly type: "Drawn"; readonly owed: number }
    | { readonly type: "Hidden"; readonly owed: number }
    | { readonly type: "Leaving"; readonly owed: number }
    | { readonly type: "Gone" }

  export type Event = "Wrote" | "Answered" | "Hid" | "Showed" | "Left"

  export const DRAWN: State = { type: "Drawn", owed: 0 }
  export const HIDDEN: State = { type: "Hidden", owed: 0 }

  // Each effect's verdicts, which the program declares on the effect (`Kind::verdicts`, generated as `VERDICTS`).
  export type Table<K extends string> = { readonly [N in K]: Verdicts }

  // Whether the effect's answer is owed to a page that has been let go.
  export const writes = <K extends string>(table: Table<K>, kind: K): boolean => table[kind].owing === "Answer"

  // A program keeps its subscriptions while it is drawn or hidden; one let go keeps none, though it runs on for its writes.
  export const listens = (s: State): boolean => s.type === "Drawn" || s.type === "Hidden"

  export const verdict = <K extends string>(table: Table<K>, s: State, kind: K): Verdict => {
    switch (s.type) {
      case "Drawn":
        return "Performs"
      case "Hidden":
        return table[kind].hidden
      case "Leaving":
        return table[kind].leaving
      case "Gone":
        return "Drops"
    }
  }

  const by = (owed: number, e: Event): number => {
    switch (e) {
      case "Wrote":
        return owed + 1
      case "Answered":
        return owed - 1
      case "Hid":
      case "Showed":
      case "Left":
        return owed
    }
  }

  export const step = (s: State, e: Event): State => {
    switch (s.type) {
      case "Drawn":
      case "Hidden": {
        const owed = by(s.owed, e)
        if (e === "Left") return owed === 0 ? { type: "Gone" } : { type: "Leaving", owed }
        const type = e === "Hid" ? "Hidden" : e === "Showed" ? "Drawn" : s.type
        return { type, owed }
      }
      case "Leaving": {
        const owed = by(s.owed, e)
        return owed === 0 ? { type: "Gone" } : { type: "Leaving", owed }
      }
      case "Gone":
        return s
    }
  }
}
export default drain
