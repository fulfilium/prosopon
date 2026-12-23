// The counter's page: the framework's painter over the counter's program.

import plain from "../prosopon/plain"
import init, { CounterPage } from "./counter.js"

await init({ module_or_path: new URL("./counter_bg.wasm", import.meta.url) })
plain.mount({ page: "counter", make: flags => new CounterPage(flags) })
