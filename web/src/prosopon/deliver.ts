// An input handed to a page's class. An answer's text crosses beside its input (`Hosted::reply`), so the page parses it
// once into the type it reads, and nothing prints it again.

import type { Answer, Handle, Reading } from "../wire/generated/viewtree"

// The patches of the step, or undefined when the input names an ask the page no longer holds.
export type Page = {
  readonly input: (json: string) => Uint8Array | undefined
  readonly reply: (json: string, text: Uint8Array) => Uint8Array | undefined
  // The name of the ask a handle stands for; undefined once it stands for none.
  readonly asked: (handle: number) => string | undefined
}

// The inputs that carry an answer: a held question's reading, a one-time question's answer and the store's answer to a page
// runtime's send.
type Carrying = {
  readonly type: string
  readonly ask?: Handle
  readonly behind?: unknown
  readonly reading?: Reading<Answer>
  readonly answer?: Answer
  readonly body?: Uint8Array
  readonly at?: number
}

// An input as a measure names it: its case, and the handle and name of the ask it answers where it answers one. The
// rehearsal names its inputs too, so the code that names them is compiled before a page needs it.
export const named = (page: Page, input: Carrying): string =>
  input.ask === undefined ? input.type : `${input.type} ${input.ask} ${page.asked(input.ask) ?? "gone"}`

export const deliver = (page: Page, input: Carrying): Uint8Array | undefined =>
  input.type === "Held" && input.reading?.type === "Val" && input.reading.v.type === "Done"
    ? page.reply(JSON.stringify({ type: "Held", ask: input.ask, behind: input.behind }), input.reading.v.body)
    : input.type === "Answered" && input.answer?.type === "Done"
      ? page.reply(JSON.stringify({ type: "Answered", ask: input.ask }), input.answer.body)
      : input.type === "Stored" && input.body !== undefined
        ? page.reply(JSON.stringify({ type: "Stored", ask: input.ask, at: input.at }), input.body)
        : page.input(JSON.stringify(input))
export default deliver
