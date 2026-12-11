// The viewer's fixture stores (`crates/prosopon-viewer/tests/support/fixture.rs`), written by the same code the Rust scene
// reads them with, into `<site>/fixture/` of a built page, so the page reads them from the host that served it.

import { execFileSync } from "node:child_process";
import { join } from "node:path";

export function fixtureStores(site: string): void {
  execFileSync("cargo", ["run", "--quiet", "-p", "prosopon-viewer", "--example", "fixture", "--", join(site, "fixture")], { encoding: "utf8" });
}
