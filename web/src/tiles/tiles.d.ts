// The tiles demo's wasm module (`crates/prosopon-tiles`), copied beside the bundle by `web/run.sh`: declared so `tsc`
// resolves `import("./tiles.js")` while esbuild keeps it external.

import type { Program } from "../prosopon/program"

export default function init(input: { readonly module_or_path: URL | string }): Promise<unknown>

/** `ScreenLeaf`: the application whose page it is. */
export type Leaf = { readonly type: "Todos" | "Inbox" | "Mail" | "Calendar" | "Secretary" | "Settings"; readonly leaf: null }

/** `tiles::running_kept`, in and out as JSON. */
export function running_kept(asked: string): string

/** The handle on the desk of the todos alone (`prosopon_todos::Desk`), as `prosopon/desktop.ts` calls it. */
export class TodosDesk {
  constructor(kept: string | undefined, address: string)
  /** A `tileshost::Question` in, its answer out. */
  ask(question: string): string
}

/** The handle on the desk of the six applications (`prosopon_tiles::Desk`). */
export class Desk extends TodosDesk {}

/** The pages of the applications. The flags of `TodosPage` are JSON of the page's own address, of the others `[address, Device]`. */
export class TodosPage extends Program {}
export class InboxPage extends Program {}
export class MailPage extends Program {}
export class CalendarPage extends Program {}
export class SecretaryPage extends Program {}
export class SettingsPage extends Program {}

/** The window's bar. */
export class BarPage extends Program {}
