// The talk's page: the framework's painter over its program. `?n=` says how many messages the talk has.

import plain from "../prosopon/plain"
import init, { TalkPage } from "./talk.js"

const seed = (): string => Array.from(crypto.getRandomValues(new Uint8Array(32)), byte => byte.toString(16).padStart(2, "0")).join("")
const messages = Number(new URLSearchParams(location.search).get("n") ?? 200)

await init({ module_or_path: new URL("./talk_bg.wasm", import.meta.url) })
plain.mount({ page: "talk", make: flags => new TalkPage(flags), flags: () => JSON.stringify([[seed(), seed(), seed()], messages]) })
