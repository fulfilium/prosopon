// The effects of `prosopon::Effect` that the browser performs the same way for any application, as the handlers
// `host.mount` takes: an application spreads `performs(ports)` into its table and adds the rest, which name its own
// registers, address and tiles, and the cases of its own effect sum.

import type { Effect, Input, Politeness } from "../wire/generated/prosopon"
import type { Answer, Handle } from "../wire/generated/viewtree"
import announce from "./announce"
import type host from "./host"
import scroll from "./scroll"

export namespace effects {
  type Common = Effect<Handle, never>
  export type Performed = "Get" | "Post" | "Timer" | "Focus" | "Scroll" | "Copy" | "Toast" | "Announce" | "Mark"

  // The input a handler sends: the answer to its effect's ask.
  export type Answering = Extract<Input<never, Handle, Handle, Handle>, { readonly type: "Answered" }>

  export type Action = { readonly label: string; readonly onClick: () => void }

  // What the application gives the handlers: the box it asks, and the notices it draws.
  export type Ports = {
    readonly read: (path: string) => Promise<Answer>
    // What the box wrote for it is named with `writes.wrote`, so every page can tell which state holds it.
    readonly post: (path: string, body: unknown) => Promise<Answer>
    // Gives the function that withdraws the notice.
    readonly toast: (words: string, action: Action | undefined, within: HTMLElement) => () => void
  }

  // A notice is drawn by `toast` and said to a screen reader. The function it gives withdraws what is drawn.
  export const notice = (toast: Ports["toast"], words: string, politeness: Politeness, action: Action | undefined, within: HTMLElement): (() => void) => {
    announce.shared().say(words, politeness)
    return toast(words, action, within)
  }

  const utf8 = new TextEncoder()

  // A value as the answer of an ask that was done.
  export const done = (value: unknown): Answer => ({ type: "Done", body: utf8.encode(JSON.stringify(value)) })

  // A status of 500 or more is no verdict: the server may come back. Below that, it answered.
  export const reached = (status: number): boolean => status < 500

  // The answer of a request: `answer` of what the server said, and `Unreached` where it gave no verdict, which is no
  // response, a connection that drops while `answer` reads, or a status `reached` rules out.
  export const heard = (request: Promise<Response>, answer: (response: Response) => Promise<Answer>): Promise<Answer> => {
    const unreached = (): Answer => ({ type: "Unreached" })
    return request.then(response => (reached(response.status) ? answer(response) : unreached())).catch(unreached)
  }

  // The answer to `ask`, sent to the program, and told to the host as sent.
  export const answered =
    <X>(at: host.At<Answering, X>, ask: Handle) =>
    (answer: Answer): void => {
      at.send({ type: "Answered", ask, answer })
      at.answered()
    }

  export const performs = <X extends { readonly box: () => Element }>(ports: Ports): Pick<host.Handlers<Answering, Common, X>, Performed> => {
    // Its regions are in the document before the first words are said.
    const speech = announce.shared()
    const say = (words: string, politeness: Politeness, within: HTMLElement): void => void notice(ports.toast, words, politeness, undefined, within)
    return {
      Get: (e, at) => void ports.read(e.path).then(answered(at, e.ask)),
      Post: (e, at) => void ports.post(e.path, e.body).then(answered(at, e.ask)),
      Timer: (e, at) => at.later(e.after, () => answered(at, e.ask)(done(Date.now()))),
      Focus: (e, at) => {
        const target = at.field(e.field)
        const busy = document.activeElement
        if (!(target instanceof HTMLElement)) return
        if (busy !== target && (busy instanceof HTMLInputElement || busy instanceof HTMLTextAreaElement)) return
        target.focus()
        // A field takes the caret at the end of its words; anything else is brought into sight.
        if (target instanceof HTMLInputElement || target instanceof HTMLTextAreaElement) return target.setSelectionRange(target.value.length, target.value.length)
        return target.scrollIntoView({ block: "nearest" })
      },
      Scroll: (e, at) => (e.to.type === "Keep" ? undefined : scroll.move(at.around.box(), at.root, e.to)),
      Copy: (e, at) =>
        void navigator.clipboard.writeText(e.text).then(
          () => say("Copied", "Polite", at.root),
          (x: unknown) => say(x instanceof Error ? x.message : String(x), "Assertive", at.root),
        ),
      Toast: (e, at) => say(e.words, e.kind === "Error" ? "Assertive" : "Polite", at.root),
      Announce: e => speech.say(e.words, e.politeness),
      Mark: e => void requestAnimationFrame(() => (performance.clearMarks(e.name), performance.mark(e.name))),
    }
  }
}
export default effects
