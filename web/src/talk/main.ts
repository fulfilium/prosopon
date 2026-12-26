// The talk's page: the framework's painter over its program. `?n=` says how many messages the talk has. `?who=Ada` and
// `?who=Bo` are the pages of two people who write to each other, each from what this browser keeps for them.

import type { Source } from "../wire/generated/prosopon"
import device from "../prosopon/device"
import effects from "../prosopon/effects"
import plain from "../prosopon/plain"
import sources from "../prosopon/sources"
import init, { LettersPage, TalkPage } from "./talk.js"

const asked = new URLSearchParams(location.search)
const who = asked.get("who")
await init({ module_or_path: new URL("./talk_bg.wasm", import.meta.url) })
if (who === "Ada" || who === "Bo") await letters(who)
else talk(Number(asked.get("n") ?? 200))

function talk(messages: number): void {
  const seed = (): string => Array.from(crypto.getRandomValues(new Uint8Array(32)), byte => byte.toString(16).padStart(2, "0")).join("")
  plain.mount({ page: "talk", make: flags => new TalkPage(flags), flags: () => JSON.stringify([[seed(), seed(), seed()], messages]) })
}

async function letters(who: "Ada" | "Bo"): Promise<void> {
  const kept = await device.open(`letters-${who}`)
  // The keys of an example, which anybody may know.
  const seeds = ["a", "b", "c"].map(digit => digit.repeat(64))
  plain.mount({
    page: "letters",
    make: flags => new LettersPage(flags),
    flags: () => JSON.stringify({ who, seeds, device: kept.held }),
    listen: (slot, source: Extract<Source<never, never, string>, { type: "Stream" | "Device" }>, send) => (source.type === "Stream" ? sources.open(source.from, slot, send) : kept.listen(slot, send)),
    ports: { post: effects.posted },
    device: kept,
  })
}
