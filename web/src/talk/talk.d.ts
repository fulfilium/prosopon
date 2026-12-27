// The talk's wasm module (`crates/prosopon-talk`), copied beside the bundle by `web/run.sh`: declared so `tsc`
// resolves `import("./talk.js")` while esbuild keeps it external.

import type { Program } from "../prosopon/program"

export default function init(input: { readonly module_or_path: URL | string }): Promise<unknown>

/** The talk's page. */
export class TalkPage extends Program {}

/** What Ada and Bo write to each other. */
export class LettersPage extends Program {}
