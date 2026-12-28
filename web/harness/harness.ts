// What a browser scene needs: one headless browser for the file, a phone-sized page, and `scene`, which names a test and
// keeps a screenshot of the page when it fails.

import { spawn } from "node:child_process";
import { after, test } from "node:test";
import { mkdirSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

import type { Page } from "./cdp";
import { launch } from "./cdp";
import stay from "../src/prosopon/stay";

export const PHONE: readonly [number, number] = [390, 844];

export const SHOTS = process.env["PROSOPON_E2E_SHOTS"] ?? join(tmpdir(), "prosopon-e2e-shots");

/** Until what stands on the page has stood there so long that the page takes a raw press on it (`stay.ts`). */
export const stands = (): Promise<void> => new Promise((done) => setTimeout(done, stay.WINDOW_MS));

export interface Suite {
  readonly page: Page;
  /** Another tab of the same browser, of the size the suite's page has. */
  tab: () => Promise<Page>;
  /** Register one test; on failure its screenshot is written under the name. */
  scene: (name: string, body: () => Promise<void>) => void;
}

const slug = (name: string): string => name.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "");

/** `flags` are Chromium's own, for what the scene needs of the browser: a fake microphone, a language. */
export async function suite(prefix: string, size: readonly [number, number] = PHONE, flags: readonly string[] = []): Promise<Suite> {
  mkdirSync(SHOTS, { recursive: true });
  const browser = await launch("Hidden", flags);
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

/** A command that is serving: the address it printed, and its end. */
export interface Server {
  readonly address: string;
  /** Kills it, and answers once it is gone, so what follows can take its port. */
  stop: () => Promise<void>;
}

/**
 * Runs a command that serves until killed and prints its address as its one line. It runs until `stop`: no hook is made
 * here, because a hook made inside a test ends with that test.
 */
export async function served(command: string, args: readonly string[]): Promise<Server> {
  const server = spawn(command, args, { stdio: ["ignore", "pipe", "inherit"] });
  const gone = new Promise<void>((done) => server.on("exit", () => done()));
  const address = await new Promise<string>((found, lost) => {
    server.on("error", lost);
    server.on("exit", (code) => lost(new Error(`${command} ${args.join(" ")} ended (${code}) before it served`)));
    server.stdout?.on("data", (line) => found(line.toString().trim()));
  });
  return {
    address,
    stop: () => {
      server.kill();
      return gone;
    },
  };
}

/** `served` until the file's tests end. Call it outside a test. */
export async function servedForSuite(command: string, args: readonly string[]): Promise<string> {
  const server = await served(command, args);
  after(server.stop);
  return server.address;
}

/**
 * Serves a built page's directory on a free loopback port until the file's tests end, and answers its address. The
 * directory holds `serve.mjs`, the file server, beside the page, as every build of a Prosopon page leaves it, so a page
 * built outside this repository is served by the same harness as the ones in it.
 */
export async function serveSite(site: string): Promise<string> {
  return servedForSuite("node", [join(site, "serve.mjs"), site, "0"]);
}
