// What a browser scene needs: one headless browser for the file, a phone-sized page, and `scene`, which names a test and
// keeps a screenshot of the page when it fails.

import { after, test } from "node:test";
import { mkdirSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

import type { Page } from "./cdp";
import { launch } from "./cdp";

export const PHONE: readonly [number, number] = [390, 844];

const SHOTS = process.env["PROSOPON_E2E_SHOTS"] ?? join(tmpdir(), "prosopon-e2e-shots");

export interface Suite {
  readonly page: Page;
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
