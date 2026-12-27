// The board's page: the framework's painter over its program, started with the seeds of three keys and the names of two runs, drawn here.

import plain from "../prosopon/plain"
import seed from "../prosopon/seed"
import init, { BoardPage } from "./board.js"

await init({ module_or_path: new URL("./board_bg.wasm", import.meta.url) })
plain.mount({ page: "board", make: flags => new BoardPage(flags), flags: () => JSON.stringify([[seed.drawn(), seed.drawn(), seed.drawn()], [seed.drawn(), seed.drawn()]]) })
