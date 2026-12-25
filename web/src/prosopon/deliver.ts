// An input handed to a page's class. An answer's text crosses beside its input (`Hosted::reply`), so the page parses it
// once into the type it reads, and nothing prints it again.

import type { Input } from "../wire/generated/prosopon"
import type { Handle } from "../wire/generated/viewtree"
import type { sources } from "./sources"

// The patches of the step, or undefined when the input names an ask the page no longer holds.
export type Page = {
  readonly input: (json: string) => Uint8Array | undefined
  readonly reply: (json: string, text: Uint8Array) => Uint8Array | undefined
  // The name of the ask a handle stands for; undefined once it stands for none.
  readonly asked: (handle: number) => string | undefined
}

// Every input a host is given: the generated inputs of `prosopon::Sub`, with an application's own context, and what a page
// runtime is told, the store's words and a press on Undo. Several of their fields share a name across cases (`at`), so a
// case is read by its `type`.
export type Carrying = Input<object, Handle, Handle, Handle> | sources.Stored | sources.Undone

// An input as a measure names it: its case, and the handle and name of the ask it answers where it answers one. The
// rehearsal names its inputs too, so the code that names them is compiled before a page needs it.
export const named = (page: Page, input: Carrying): string =>
  input.type === "Context" || input.type === "Moved" ? input.type : `${input.type} ${input.ask} ${page.asked(input.ask) ?? "gone"}`

export const deliver = (page: Page, input: Carrying): Uint8Array | undefined =>
  input.type === "Held" && input.reading.type === "Val" && input.reading.v.type === "Done"
    ? page.reply(JSON.stringify({ type: "Held", ask: input.ask, behind: input.behind, at: input.at ?? null, whose: input.whose }), input.reading.v.body)
    : input.type === "Answered" && input.answer.type === "Done"
      ? page.reply(JSON.stringify({ type: "Answered", ask: input.ask }), input.answer.body)
      : input.type === "Stored"
        ? page.reply(JSON.stringify({ type: "Stored", ask: input.ask, at: input.at, whose: input.whose }), input.body)
        : page.input(JSON.stringify(input))
export default deliver
