// What the compiler refuses of a program's own effects and sources. `tsc -p web` reads this file and nothing runs it: a
// line under `@ts-expect-error` that compiles is an error.

import effects from "../src/prosopon/effects"
import plain from "../src/prosopon/plain"
import sources from "../src/prosopon/sources"
import type { Waits } from "../src/wire/generated/prosopon"
import type { Handle } from "../src/wire/generated/viewtree"

type Opened = { readonly type: "Began"; readonly rate: number } | { readonly type: "Missing" }
type Wants = { readonly type: "Open"; readonly ask: Waits<Handle, Opened> } | { readonly type: "Hold"; readonly late: number; readonly ask: Waits<Handle, number> }

const Open = async (): Promise<Opened> => ({ type: "Missing" })
const Hold = async (e: { readonly late: number }): Promise<number> => e.late
export const right: effects.Own<Wants> = { Open, Hold }

// @ts-expect-error a case that is not performed
export const missing: effects.Own<Wants> = { Open }
// @ts-expect-error a case of another name
export const misspelt: effects.Own<Wants> = { Open, Hold, Hodl: Hold }
// @ts-expect-error an answer of another type
export const shape: effects.Own<Wants> = { Open: async () => ({ type: "Began" }), Hold }
// @ts-expect-error a field the effect does not have
export const field: effects.Own<Wants> = { Open, Hold: async e => e.later }
// @ts-expect-error an effect that has the name of a framework's
export const taken: effects.Own<{ readonly type: "Get"; readonly ask: Waits<Handle, number> }> = { Get: async () => 1 }
// @ts-expect-error an ask that says nothing of its answer
export const untold: effects.Own<{ readonly type: "Open"; readonly ask: Handle }> = { Open }

const page = { page: "own", make: () => { throw new Error("nothing runs this") } }
export const mounted = (): void => void plain.mount<never, never, never, Wants>({ ...page, own: { Open, Hold: async e => e.late } })
// @ts-expect-error an answer of another type, written where the page is mounted
export const mountedWrong = (): void => void plain.mount<never, never, never, Wants>({ ...page, own: { Open, Hold: async () => "late" } })
// @ts-expect-error a page with effects of its own that does not say who performs them
export const unmounted = (): void => void plain.mount<never, never, never, Wants>(page)
// @ts-expect-error a page that performs what its program never asks for
export const idle = (): void => void plain.mount({ ...page, own: right })

export const news = (from: Waits<"Sound", Opened>): void => {
  const tell = sources.says(from, 0, () => {})
  tell({ type: "Began", rate: 48000 }, "Outside")
  // @ts-expect-error news of another type
  tell({ type: "Begun" }, "Outside")
}
