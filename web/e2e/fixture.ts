// The viewer's fixture stores, into `<site>/fixture/` of a built page, so the page reads them from the host that served it:
// the ones written by the code the Rust scene reads them with (`crates/prosopon-viewer/tests/support/fixture.rs`), and the
// library's own `alpha`, `beta` and `gamma` (`crates/prosopon-viewer/tests/stores`), in `fixture/library/`.

import { execFileSync } from "node:child_process";
import { cpSync } from "node:fs";
import { join } from "node:path";

export function fixtureStores(site: string): void {
  execFileSync("cargo", ["run", "--quiet", "-p", "prosopon-viewer", "--example", "fixture", "--", join(site, "fixture")], { encoding: "utf8" });
  cpSync("crates/prosopon-viewer/tests/stores", join(site, "fixture", "library"), { recursive: true });
}
