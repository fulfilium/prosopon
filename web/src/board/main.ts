// The board's page: the framework's painter over its program, started with three seeds drawn here.

import plain from "../prosopon/plain"
import init, { BoardPage } from "./board.js"

const seed = (): string => Array.from(crypto.getRandomValues(new Uint8Array(32)), byte => byte.toString(16).padStart(2, "0")).join("")

await init({ module_or_path: new URL("./board_bg.wasm", import.meta.url) })
plain.mount({ page: "board", make: flags => new BoardPage(flags), flags: () => JSON.stringify([seed(), seed(), seed()]) })
