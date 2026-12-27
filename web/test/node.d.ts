/**
 * What the tests under `web/test/` call beyond `web/harness/node.d.ts`, which declares `node:test` and
 * `node:assert/strict`.
 */

declare module "node:crypto" {
  /** Enough of `createHash` to rehash a sealed object's literal the way the
   * store names it: sha256 over the UTF-8 bytes, hex out. */
  export function createHash(algorithm: string): {
    update(data: string, encoding: string): { digest(encoding: string): string };
  };
  /** Enough of Ed25519 to sign an object as a device key does: a key pair, its public half as SPKI DER (the raw key is
   * its last 32 bytes), and a signature of bytes. */
  export interface KeyObject {
    export(options: { format: "der"; type: "spki" }): Uint8Array;
  }
  export function generateKeyPairSync(type: "ed25519"): { publicKey: KeyObject; privateKey: KeyObject };
  export function sign(algorithm: null, data: Uint8Array, key: KeyObject): Uint8Array;
}

/** Runs `then` after the promises that are settled by now were answered. */
declare function setImmediate(then: () => void): void;
