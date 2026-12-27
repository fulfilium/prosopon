// The source field alone on a page: the machine of `crates/prosopon-source`, the host of `prosopon/sourcefield.ts` and the
// typesetter in `worker.ts`. It reaches the framework alone.

import away from "../prosopon/away"
import sourcefield from "../prosopon/sourcefield"
import sourcework from "../prosopon/sourcework"
import init, { SourceField } from "./source.js"

// A few lines that show each part: a heading, a call, a number in math, and a name to ask about.
const SAMPLE = `= Ada's notes

#let total = 3 + 4
The total is #total, and $x^2 + 1$ in math.
`

await init({ module_or_path: new URL("./source_bg.wasm", import.meta.url) })

const root = document.getElementById("root")
if (root === null) throw new Error("the page has no #root")

// `?text=` opens the field with other text, which the browser scene uses.
const source = new URLSearchParams(location.search).get("text") ?? SAMPLE

sourcefield.mount(root, {
  machine: new SourceField(),
  worker: away({ spawn: () => new Worker(new URL("./worker.js", import.meta.url), { type: "module" }), ...sourcework.waits }),
  source,
})
