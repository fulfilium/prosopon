// The example's wasm module (`crates/prosopon-example`), copied beside the bundle by `web/run.sh`: declared
// so `tsc` resolves `import("./example.js")` while esbuild keeps it external.

import type { Program } from "../prosopon/program"

export default function init(input: { readonly module_or_path: URL | string }): Promise<unknown>

/** The store of record, kept in the page: a page's send in, the answer to it out. */
export class ExampleOffice {
  constructor(run: string, actor: string)
  frame(): string
  send(body: string): string
  get(path: string): string
  free(): void
}

/** The office before any write, as an answer of it. */
export function opening(): string

/** The desk, kept in the page: it asks for amounts, and judges the answers that the phone posts. */
export class DeskOffice {
  constructor(run: string)
  asks(id: string, amount: number, at: number): void
  // `phone` is the public key of the phone.
  admits(phone: string): void
  send(phone: string, body: string): { readonly status: number; readonly body: string }
  free(): void
}

/** The Desk page, whose answers the device keeps and signs, and the desk judges. */
export class DeskPage extends Program {}

/** The Tally page, which counts the tasks added. */
export class TallyPage extends Program {}

/** The store that the example page and the Tally page share, for a worker. */
export class ExampleThread extends Program {}

/** The example page, which writes tasks to the office. */
export class ExamplePage extends Program {}

/** The About page, which only reads what the office answers. */
export class AboutPage extends Program {}

/** The Lines page, a list that keeps its place in the address. */
export class LinesPage extends Program {}

/** The Talk page, a chat whose sends a relay is slow to answer. */
export class TalkPage extends Program {}

/** The Answers page, a talk whose messages hold more than words. */
export class AnswersPage extends Program {}

/** The Dial page, whose picture `dial` draws. */
export class DialPage extends Program {}

/** The Films page, two short films and a page for each. */
export class FilmsPage extends Program {}

/** The dial's fills, from the count of marks the view names and the time in seconds. The colours are `0xrrggbbaa`. */
export function dial(marks: string, seconds: number, wide: number, high: number, mark: number, hand: number): Uint32Array
