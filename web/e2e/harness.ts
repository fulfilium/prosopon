// What a browser scene needs: one headless browser for the file, a phone-sized page, and `scene`, which names a test and
// keeps a screenshot of the page when it fails.

import { execFileSync, spawn } from "node:child_process";
import { after, test } from "node:test";
import { mkdirSync, mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

import type { Page } from "./cdp";
import { launch } from "./cdp";

export const PHONE: readonly [number, number] = [390, 844];

export const SHOTS = process.env["PROSOPON_E2E_SHOTS"] ?? join(tmpdir(), "prosopon-e2e-shots");

export interface Suite {
  readonly page: Page;
  /** Another tab of the same browser, of the size the suite's page has. */
  tab: () => Promise<Page>;
  /** Register one test; on failure its screenshot is written under the name. */
  scene: (name: string, body: () => Promise<void>) => void;
}

const slug = (name: string): string => name.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "");

export async function suite(prefix: string, size: readonly [number, number] = PHONE): Promise<Suite> {
  mkdirSync(SHOTS, { recursive: true });
  const browser = await launch();
  after(() => browser.close());
  const page = browser.page;
  await page.viewport(size[0], size[1]);
  return {
    page,
    tab: async () => {
      const other = await browser.tab();
      await other.viewport(size[0], size[1]);
      return other;
    },
    scene(name, body) {
      test(`${prefix}: ${name}`, async () => {
        try {
          await body();
        } catch (error: unknown) {
          const path = join(SHOTS, `${prefix}-${slug(name)}.png`);
          await page.screenshot(path).catch(() => {
            // A browser that has died cannot photograph itself; the original failure is the one to report.
          });
          throw new Error(`${error instanceof Error ? error.message : String(error)}\n  screenshot: ${path}`);
        }
      });
    },
  };
}

/**
 * Serves a built page's directory on a free loopback port until the file's tests end, and answers its address. The
 * directory holds `serve.mjs`, the file server, beside the page, as every build of a Prosopon page leaves it, so a page
 * built outside this repository is served by the same harness as the ones in it.
 */
export async function serveSite(site: string): Promise<string> {
  const server = spawn("node", [join(site, "serve.mjs"), site, "0"], { stdio: ["ignore", "pipe", "pipe"] });
  after(() => void server.kill());
  // The server prints its address as its one line.
  return new Promise<string>((found, lost) => {
    server.on("error", lost);
    server.stdout?.on("data", (line) => found(line.toString().trim()));
  });
}

/**
 * Builds the application `app` (`web/run.sh`) and serves it (`serveSite`). `prepare` adds what the scene reads from the
 * same host to the built directory before it is served.
 */
export async function serve(app: string, prepare: (site: string) => void = () => {}): Promise<string> {
  const site = mkdtempSync(join(tmpdir(), `prosopon-${app}-`));
  execFileSync("web/run.sh", [app, "build", site], { encoding: "utf8" });
  prepare(site);
  return serveSite(site);
}
