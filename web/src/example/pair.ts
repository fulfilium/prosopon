// The two programs of `?page=tally` and the worker that holds their store (`worker.ts`). The office is in the page's
// module, where it outlives the worker. So a letter of the worker goes back to the page, which posts it to the office.

import type { Device } from "../wire/generated/prosopon"
import seed from "../prosopon/seed"
import { opening } from "./example.js"

// Who is signed in.
export const PERSON = "ada"
export const OFFICE = "/office"
// The name of what the device keeps for the two.
export const KEPT = `example-tally-${PERSON}`

// How each of the three opens the store: as it is before any write, with what the device kept.
export const flags = (device: Device): string =>
  JSON.stringify({ run: seed.drawn(), actor: PERSON, epoch: Date.now(), store: JSON.parse(opening()), device, holder: "Thread" })

// The name of a post is drawn, so that a new worker does not take the answer to a post of the one before.
type Post = { readonly post: string; readonly body: string }
type Answer = { readonly post: string; readonly answer: { readonly status: number; readonly body: string } | null }

// The page's half: posts what comes over the channel `name`. A post that the worker gave up still runs to its end here.
export const carry = (name: string): void => {
  const channel = new BroadcastChannel(name)
  channel.onmessage = ({ data: { post, body } }: MessageEvent<Post>): void => {
    const says = (answer: Answer["answer"]): void => channel.postMessage({ post, answer } satisfies Answer)
    fetch(OFFICE, { method: "POST", body })
      .then(async response => says({ status: response.status, body: await response.text() }))
      .catch(() => says(null))
  }
}

// The worker's half: what a `fetch` of the office would be.
export const through = (name: string): ((body: string, signal: AbortSignal) => Promise<Response>) => {
  const channel = new BroadcastChannel(name)
  return (body, signal) =>
    new Promise((answered, fail) => {
      const post = crypto.randomUUID()
      const heard = ({ data }: MessageEvent<Answer>): void => {
        if (data.post !== post) return
        channel.removeEventListener("message", heard)
        if (data.answer === null) fail(new TypeError("offline"))
        else answered(new Response(data.answer.body, { status: data.answer.status }))
      }
      channel.addEventListener("message", heard)
      signal.addEventListener("abort", () => (channel.removeEventListener("message", heard), fail(signal.reason)))
      channel.postMessage({ post, body } satisfies Post)
    })
}
