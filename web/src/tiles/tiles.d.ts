// The tiles demo's wasm module (`crates/prosopon-tiles`), copied beside the bundle by `web/run.sh`: declared so `tsc`
// resolves `import("./tiles.js")` while esbuild keeps it external.

import type { Program } from "../prosopon/program"
import type { Press } from "../wire/generated/tileshost"

export default function init(input: { readonly module_or_path: URL | string }): Promise<unknown>

/** `ScreenLeaf`: the application whose page it is. */
export type Leaf = { readonly type: "Todos" | "Inbox" | "Mail" | "Calendar" | "Secretary" | "Settings"; readonly leaf: null }

/** `bar::Does`: what a press on the bar asks. */
export type Does = { readonly type: "Done"; readonly todo: number } | { readonly type: "Ask" } | { readonly type: "Press"; readonly press: Press }

/** `tiles::running_kept`, in and out as JSON. */
export function running_kept(asked: string): string

/**
 * The desktop of the todos alone (`prosopon_todos::Desk`), as the host's `tiles.Circuit` reads it. What is JSON is JSON of
 * the types of `tileshost.ts`.
 */
export class TodosDesk {
  /** `kept` is what `kept()` answered on this device before, if it did. */
  constructor(kept: string | undefined)
  kept(): string
  /** `front` is a `Front`. */
  arrives(address: string, before: string | undefined, front: string): string
  room(w: number, h: number, stands: string): void
  /** A `Press` in, a `Step | null` out. */
  pressed(press: string): string
  /** A `Followed` out. */
  followed(from: string, written: string): string
  /** A `Touch` in, an `Answer` out. */
  touched(touch: string): string
  /** What the page at `address` is called over its window. */
  name(address: string): string
  /** `desk::Beside`, what the bar and Home are told. */
  beside(): string
  /** `prosopon_todos::Around`, what the todos' page at `address` is told. */
  around_todo(address: string): string
  /** The `Drawing<Leaf>`. */
  drawing(): string
  free(): void
}

/** The desktop of the six applications: what `TodosDesk` has, and what they have among them. */
export class Desk extends TodosDesk {
  /** `views::Around`, what the pages of five applications are told. */
  around(): string
  /** A talk page's `views::Asked` in. */
  asked(body: string): void
  done(todo: number): void
  /** A `Step | null` out. */
  ask(): string
}

/** The pages of the applications. The flags of `TodosPage` are JSON of the page's own address, of the others `[address, Device]`. */
export class TodosPage extends Program {}
export class InboxPage extends Program {}
export class MailPage extends Program {}
export class CalendarPage extends Program {}
export class SecretaryPage extends Program {}
export class SettingsPage extends Program {}

/** The window's bar. */
export class BarPage extends Program {}
