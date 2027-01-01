// The todos alone on a desktop: the desk of `crates/prosopon-todos`, which depends on none of the other applications, in
// the host of `prosopon/tiles.ts` (`desktop.ts`). One application has no Home and its bar holds the line at the bottom alone.

import { desktop } from "./desktop"
import init, { TodosDesk, TodosPage, running_kept } from "./tiles.js"

await init({ module_or_path: new URL("./tiles_bg.wasm", import.meta.url) })

const KEPT = "prosopon-todos"
const desk = new TodosDesk(localStorage.getItem(KEPT) ?? undefined)

const { bar, arrive } = await desktop<null>({
  desk,
  key: KEPT,
  running_kept,
  // The desktop's address of a todo is the todo's own.
  program: (_, page) => ({ Page: TodosPage, flags: page, around: () => JSON.parse(desk.around_todo(page)) }),
})

// One application alone has nothing of its own to do with a page here.
bar(desk, () => {})

await arrive()
