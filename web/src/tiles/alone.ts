// The todos alone on a desktop (`prosopon/desktop.ts`): the desk of `crates/prosopon-todos`, which depends on none of the
// other applications. One application has no Home and its bar holds the line at the bottom alone.

import desktop from "../prosopon/desktop"
import init, { BarPage, TodosDesk, TodosPage, running_kept } from "./tiles.js"

await init({ module_or_path: new URL("./tiles_bg.wasm", import.meta.url) })

await desktop.mount<null>({
  Door: TodosDesk,
  Bar: BarPage,
  running_kept,
  key: "prosopon-todos",
  // The desktop's address of a todo is the todo's own.
  page: (_, page) => ({ Page: TodosPage, flags: page }),
})
