/**
 * The browser and `crates/simulator` are two interpreters of what a page asks for, and they agree: a schedule that the
 * simulator ran (`crates/simulator/examples/tapes.rs`) is played here with real tabs, IndexedDB, `fetch` and
 * `EventSource`, and after each move of it each program was told the same and has asked for the same.
 *
 * The network is this file's own server. It holds each request, answer and frame until the schedule says what becomes of
 * it. The clock of a page stands still until the schedule moves it, and the page draws the name of its run from the tape.
 * A write to a device waits until the log says what became of it, and so does each object that the device signs.
 */

import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import type { Server, ServerResponse } from "node:http";
import { createServer } from "node:http";
import { extname, join } from "node:path";
import { after } from "node:test";

import type { Page } from "../harness/cdp";
import { SHOTS, suite } from "../harness/harness";
import { built } from "./apps";

const WHO = ["Ada", "AdaToo", "Bo"] as const;
type Who = (typeof WHO)[number];
type Parcel = { readonly Request: readonly [Who, number] } | { readonly Answer: readonly [Who, number] } | { readonly Frame: Who };
type Move =
  | { readonly Act: readonly [Who, string] }
  | { readonly Arrive: Parcel }
  | { readonly Again: Parcel }
  | { readonly Lose: Parcel }
  | { readonly Cut: Who }
  | { readonly Back: Who }
  | { readonly Wait: number }
  | { readonly Open: Who }
  | { readonly Close: Who }
  | { readonly Device: readonly [Who, "NoRoom"] };
/** A line of a page's log (`simulator::Line`), its JSON not yet read. */
type Line = { readonly type: string } & Readonly<Record<string, unknown>>;
interface Step {
  readonly happens: Move;
  readonly now: number;
  readonly lines: Readonly<Partial<Record<Who, readonly Line[]>>>;
  readonly on_their_way: readonly Parcel[];
}

const tapes: Readonly<Record<string, readonly Step[]>> = JSON.parse(
  execFileSync("cargo", ["run", "--quiet", "-p", "simulator", "--example", "tapes"], { encoding: "utf8" }),
);

/**
 * What a page runs before its own script: a clock that `ring` moves, the chance that the tape recorded, the keys of the
 * simulator's devices (`worlds/keys.rs`), which the page asks for in the order Ada, Bo, its program's class
 * with each call written down, in `keeps` what lets each write to its device go on, and in `signs` what lets each
 * signature of an object. A report is signed as its letter goes, and no line of the log says so.
 */
const WATCHED = `
const recorded = new URLSearchParams(location.search);
let now = Number(recorded.get("now"));
crypto.getRandomValues = bytes => (bytes.set(recorded.get("run").match(/../g).map(byte => parseInt(byte, 16))), bytes);
const timers = new Map(), soon = window.setTimeout.bind(window), never = window.clearTimeout.bind(window);
const { subtle } = crypto, seeds = ["b", "c"].map(digit => digit.repeat(64));
subtle.generateKey = async (algorithm, extractable) => {
  const der = Uint8Array.from(("302e020100300506032b657004220420" + seeds.shift()).match(/../g).map(byte => parseInt(byte, 16)));
  const read = await subtle.importKey("pkcs8", der, algorithm, true, ["sign"]);
  const { kty, crv, x } = await subtle.exportKey("jwk", read);
  return {
    privateKey: await subtle.importKey("pkcs8", der, algorithm, extractable, ["sign"]),
    publicKey: await subtle.importKey("jwk", { kty, crv, x }, algorithm, true, ["verify"]),
  };
};
Date.now = () => now;
window.setTimeout = (f, after = 0) => {
  if (after === 0) return soon(f, 0);
  const timer = {};
  timers.set(timer, [now + after, f]);
  return timer;
};
window.clearTimeout = timer => void (timers.delete(timer) || never(timer));
window.ring = until => {
  for (;;) {
    const [timer, [at, f]] = [...timers].sort(([, [a]], [, [b]]) => a - b)[0] ?? [null, [Infinity, null]];
    if (at > until) break;
    timers.delete(timer);
    now = at;
    f();
  }
  now = until;
};
navigator.storage.persisted = async () => true;
const heard = (window.heard = []), text = bytes => new TextDecoder().decode(bytes);
const keeps = (window.keeps = []), commits = IDBTransaction.prototype.commit;
// The opening of the device writes too, before the program is there. A transaction stays open while it has a request.
IDBTransaction.prototype.commit = function () {
  if (heard.length === 0 || this.mode !== "readwrite") return commits.call(this);
  let held = true;
  keeps.push(() => void (held = false));
  const waits = () => {
    if (held) this.objectStore(this.objectStoreNames[0]).get("").onsuccess = waits;
    else commits.call(this);
  };
  waits();
};
const signs = (window.signs = []), sign = subtle.sign.bind(subtle);
subtle.sign = async (algorithm, key, said) => {
  if (text(said).startsWith("prodrome object ")) await new Promise(go => signs.push(go));
  return sign(algorithm, key, said);
};
class Watched extends LettersPage {
  asks = "[]";
  constructor(flags) { super(flags); heard.push({ type: "Opened", flags }); }
  input(input) { heard.push({ type: "Input", input }); return super.input(input); }
  reply(reply, body) { heard.push({ type: "Reply", reply, body: text(body) }); return super.reply(reply, body); }
  wrote(name) { heard.push({ type: "Wrote", name }); return super.wrote(name); }
  // The host reads the effects first and changes the listeners first.
  effects() { return (this.asks = super.effects()); }
  subs() {
    const changes = super.subs();
    for (const change of JSON.parse(changes)) heard.push({ type: "Listens", change: JSON.stringify(change) });
    for (const effect of JSON.parse(this.asks)) heard.push({ type: "Asked", effect: JSON.stringify(effect) });
    return changes;
  }
}
export { Watched as LettersPage };
`;

const TYPES: Readonly<Record<string, string>> = { ".html": "text/html", ".css": "text/css", ".js": "text/javascript", ".wasm": "application/wasm" };
// A browser sends a request again by itself when a connection that it has used before breaks, so none is used twice.
const ONCE = { connection: "close" };

/** What is on its way between one page and the server, first sent first, and the stream that the page listens to. */
interface Link {
  // A page that is gone hears no answer.
  up: { readonly to: string; readonly body: string; readonly answers: ServerResponse | null }[];
  back: ServerResponse[];
  down: string[];
  stream: { readonly from: string; readonly answers: ServerResponse } | null;
  /** Opens the stream that the page has asked for. */
  opens: (() => void) | null;
}

const site = built("talk");
const script = `${readFileSync(join(site, "talk.js"), "utf8").replace("export class LettersPage", "class LettersPage")}${WATCHED}`;

const servers: Server[] = [];
after(() => servers.forEach(server => (server.close(), server.closeAllConnections())));

/** The page's files, and the server of `letters.rs` in the simulator's tests: it hands a letter to who listens to it now. */
async function serve(links: Readonly<Record<Who, Link>>): Promise<string> {
  const server = createServer((asked, answers) => {
    const path = new URL(asked.url, "http://127.0.0.1").pathname;
    if (!path.startsWith("/letters/")) {
      const file = path === "/" ? "/index.html" : path;
      const type = TYPES[extname(file)];
      if (type === undefined) return answers.writeHead(404, ONCE), answers.end();
      answers.writeHead(200, { ...ONCE, "content-type": type });
      return answers.end(file === "/talk.js" ? script : readFileSync(join(site, file)));
    }
    const link = links[new URL(asked.headers.referer ?? "").searchParams.get("place") as Who];
    if (asked.method === "GET") {
      const stream = { from: path, answers };
      const opens = (): void => {
        link.opens = null;
        link.stream = stream;
        answers.writeHead(200, { ...ONCE, "content-type": "text/event-stream" });
        answers.write("retry: 1\n\n");
      };
      link.opens = opens;
      return answers.on("close", () => {
        if (link.stream === stream) link.stream = null;
        if (link.opens === opens) link.opens = null;
      });
    }
    let body = "";
    asked.on("data", chunk => (body += chunk.toString()));
    asked.on("end", () => link.up.push({ to: path, body, answers }));
  });
  await new Promise<void>(ready => server.listen(0, "127.0.0.1", ready));
  servers.push(server);
  return `http://127.0.0.1:${server.address().port}`;
}

const app = await suite("tape");
const tabs: Readonly<Record<Who, Page>> = { Ada: app.page, AdaToo: await app.tab(), Bo: await app.tab() };

const ROOM = 2_000_000;
/** Fills what is left of the room, in another database, so that the next write finds none. */
const FILLED = `(async () => {
  const answer = asked => new Promise((done, lost) => ((asked.onsuccess = () => done(asked.result)), (asked.onerror = () => lost(asked.error))));
  const opening = indexedDB.open("filler");
  opening.onupgradeneeded = () => opening.result.createObjectStore("filler", { autoIncrement: true });
  const base = await answer(opening);
  const noise = size => Uint8Array.from({ length: size }, () => Math.random() * 256);
  for (let size = ${ROOM}; size >= 1; ) {
    const refused = await new Promise(done => {
      const writing = base.transaction("filler", "readwrite");
      writing.oncomplete = () => done(false);
      writing.onabort = () => done(true);
      writing.objectStore("filler").put(noise(size));
    });
    if (refused) size = Math.floor(size / 2);
  }
  base.close();
})()`;

/** The `n`th of what is on its way, which the schedule says is there. */
function there<T>(from: readonly T[], n: number): T {
  const thing = from[n];
  if (thing === undefined) throw new Error(`nothing with the number ${n} is on its way`);
  return thing;
}

function taken<T>(from: T[], n: number): T {
  const thing = there(from, n);
  from.splice(n, 1);
  return thing;
}

/** The server hands what was posted to who listens to it now. */
function handed({ to, body }: Link["up"][number], links: Readonly<Record<Who, Link>>): void {
  for (const link of Object.values(links)) if (link.stream?.from === to) link.down.push(body);
}

const said = (link: Link, letter: string): void => void link.stream?.answers.write(`data: ${letter}\n\n`);

/** The page goes. What it asked for stays on its way. */
async function left(who: Who, links: Readonly<Record<Who, Link>>): Promise<void> {
  await tabs[who].navigate("about:blank");
  links[who].up = links[who].up.map(sent => ({ ...sent, answers: null }));
  links[who].back = [];
  links[who].down = [];
}

/** What a move means here. */
async function play({ happens: move, now, lines }: Step, links: Readonly<Record<Who, Link>>, origin: string): Promise<void> {
  if ("Act" in move) {
    const [who, words] = move.Act;
    await tabs[who].type(".prosopon-field-input", words);
    return tabs[who].clickText("button", "Send");
  }
  if ("Arrive" in move) {
    if ("Request" in move.Arrive) {
      const [who, n] = move.Arrive.Request;
      const sent = taken(links[who].up, n);
      handed(sent, links);
      if (sent.answers !== null) links[who].back.push(sent.answers);
    } else if ("Answer" in move.Arrive) {
      const answers = taken(links[move.Arrive.Answer[0]].back, move.Arrive.Answer[1]);
      answers.writeHead(200, { ...ONCE, "content-type": "application/json" });
      answers.end("null");
    } else {
      const link = links[move.Arrive.Frame];
      said(link, taken(link.down, 0));
    }
    return;
  }
  if ("Again" in move) {
    if ("Request" in move.Again) handed(there(links[move.Again.Request[0]].up, move.Again.Request[1]), links);
    else if ("Frame" in move.Again) said(links[move.Again.Frame], there(links[move.Again.Frame].down, 0));
    else throw new Error("a browser takes one answer to a request");
    return;
  }
  if ("Lose" in move) {
    if ("Request" in move.Lose) taken(links[move.Lose.Request[0]].up, move.Lose.Request[1]).answers?.destroy();
    else if ("Answer" in move.Lose) taken(links[move.Lose.Answer[0]].back, move.Lose.Answer[1]).destroy();
    else {
      links[move.Lose.Frame].down = [];
      links[move.Lose.Frame].stream?.answers.destroy();
    }
    return;
  }
  if ("Cut" in move) {
    const link = links[move.Cut];
    await tabs[move.Cut].network({ offline: true, latency: 0, downloadThroughput: -1, uploadThroughput: -1 });
    // The browser's own switch refuses new requests and leaves those that wait, so their connections break here.
    for (const { answers } of link.up) answers?.destroy();
    for (const answers of link.back) answers.destroy();
    link.up = [];
    link.back = [];
    link.down = [];
    return;
  }
  if ("Back" in move) return tabs[move.Back].network(null);
  if ("Wait" in move) {
    for (const who of WHO) await tabs[who].evaluate(`window.ring?.(${now})`);
    return;
  }
  if ("Open" in move) {
    const who = move.Open;
    await left(who, links);
    const { run } = JSON.parse(String(lines[who]?.find(({ type }) => type === "Opened")?.flags));
    return tabs[who].navigate(`${origin}/?who=${who === "Bo" ? "Bo" : "Ada"}&place=${who}&now=${now}&run=${run}`);
  }
  if ("Close" in move) return left(move.Close, links);
  const tab = tabs[move.Device[0]];
  // What it holds is of the site, so a tab that has no page yet goes to one of the site's files.
  if (!(await tab.evaluate<boolean>("isSecureContext && location.protocol !== 'about:'"))) await tab.navigate(`${origin}/talk.js`);
  return tab.evaluate(FILLED);
}

/** A line with its JSON read. What a device holds has no order, so it is sorted; what is drawn is another test's. */
function read(line: Line): unknown[] {
  if (["Acted", "Drew", "Closed"].includes(line.type)) return [];
  const json = (value: unknown): unknown => JSON.parse(String(value), (key, held) => (["things", "gone"].includes(key) ? [...held].map(of => JSON.stringify(of)).sort() : held));
  const { type, name, body, ...rest } = line;
  const parts = Object.entries({ ...rest, ...(body === undefined ? {} : { body }) }).map(([key, value]) => [key, json(value)]);
  // Only the simulator tells what is asked apart from what is shown.
  return [{ type: type === "Shown" ? "Asked" : type, ...(name === undefined ? {} : { name }), ...Object.fromEntries(parts) }];
}

// `LettersPage` listens to the device first and to the other person second.
const DEVICE = 0;
const OTHER = 1;
/** The line that says that the stream is open. */
const isOpen = ({ type, reply, body }: Line): boolean => type === "Reply" && JSON.parse(String(reply)).ask === OTHER && JSON.parse(String(body)).type === "Opened";

/** What a line says of the device after the page asked something of it: the write is through, or the objects are signed. */
const didOf = ({ type, reply, input, body }: Line): "Kept" | "Signed" | null => {
  if (type === "Input") return JSON.parse(String(input)).type === "Unkept" ? "Kept" : null;
  if (type !== "Reply" || JSON.parse(String(reply)).ask !== DEVICE) return null;
  const said = JSON.parse(String(body)).type;
  return said === "Signed" ? "Signed" : said === "Heard" || said === "Took" ? "Kept" : null;
};

const onTheirWay = (links: Readonly<Record<Who, Link>>): readonly string[] =>
  WHO.flatMap(who => [
    ...links[who].up.map((_, n) => JSON.stringify({ Request: [who, n] })),
    ...links[who].back.map((_, n) => JSON.stringify({ Answer: [who, n] })),
    ...(links[who].down.length > 0 ? [JSON.stringify({ Frame: who })] : []),
  ]).sort();

async function until(holds: () => boolean, what: () => string): Promise<void> {
  for (let tries = 0; !holds(); tries++) {
    assert(tries < 200, what());
    await new Promise<void>(done => setTimeout(done, 10));
  }
}

for (const [name, steps] of Object.entries(tapes))
  app.scene(name, async () => {
    const link = (): Link => ({ up: [], back: [], down: [], stream: null, opens: null });
    const links: Readonly<Record<Who, Link>> = { Ada: link(), AdaToo: link(), Bo: link() };
    const origin = await serve(links);
    for (const who of WHO) await tabs[who].navigate("about:blank");
    // Set before the first write, because the browser remembers for a while how much room it counted.
    await app.page.quota(origin, ROOM);
    const known: Record<Who, number> = { Ada: 0, AdaToo: 0, Bo: 0 };
    for (const [n, step] of steps.entries()) {
      const { happens, lines, on_their_way } = step;
      const at = `move ${n + 1}, ${JSON.stringify(happens)}`;
      await play(step, links, origin);
      if ("Open" in happens) known[happens.Open] = 0;
      if ("Close" in happens) known[happens.Close] = 0;
      const told = (who: Who): readonly Line[] => (lines[who] ?? []).filter(line => read(line).length > 0);
      // The device answers and the server opens the stream when the tape says so. What one tab writes, another hears.
      for (const who of WHO)
        for (const [before, line] of told(who).entries()) {
          const did = didOf(line);
          if (!isOpen(line) && did === null) continue;
          const heard = known[who] + before;
          await tabs[who].waitFor(`window.heard?.length >= ${heard}`, { timeout: 4000 }).catch(() => {});
          if (isOpen(line)) {
            await until(() => links[who].opens !== null, () => `${at}: ${who} asks for no stream`);
            links[who].opens?.();
          } else {
            // What another tab keeps is heard without a write here.
            await tabs[who].waitFor(`window.keeps.length > 0 || window.signs.length > 0 || window.heard.length > ${heard}`, { timeout: 4000 }).catch(() => {});
            await tabs[who].evaluate("window.keeps.shift()?.()");
            if (did === "Kept") continue;
            await tabs[who].waitFor("window.signs.length > 0", { timeout: 4000 }).catch(() => {});
            await tabs[who].evaluate("window.signs.splice(0).forEach(go => go())");
          }
        }
      for (const who of WHO) {
        const expected = told(who).flatMap(read);
        const wanted = known[who] + expected.length;
        // What is missing or too much shows in the comparison. A stream that cannot open is given up after three tries,
        // which are three seconds apart.
        if (expected.length > 0) await tabs[who].waitFor(`window.heard?.length >= ${wanted}`, { timeout: 15_000 }).catch(() => {});
        const heard = await tabs[who].evaluate<readonly Line[]>(`(window.heard ?? []).slice(${known[who]})`);
        assert.deepEqual(heard.flatMap(read), expected, `${at}: what ${who} heard and asked`);
        known[who] = wanted;
      }
      const expected = on_their_way.map(parcel => JSON.stringify(parcel)).sort();
      const same = (): boolean => JSON.stringify(onTheirWay(links)) === JSON.stringify(expected);
      await until(same, () => `${at}: on their way are ${onTheirWay(links).join()} and not ${expected.join()}`);
    }
  });

app.scene("a browser that has no room for what it keeps says why no message can be written", async () => {
  const link = (): Link => ({ up: [], back: [], down: [], stream: null, opens: null });
  const origin = await serve({ Ada: link(), AdaToo: link(), Bo: link() });
  await app.page.navigate(`${origin}/talk.js`);
  await app.page.quota(origin, ROOM);
  await app.page.evaluate(FILLED);
  await app.page.viewport(390, 844);
  await app.page.navigate(`${origin}/?who=Ada&place=Ada&now=0&run=${"00".repeat(16)}`);
  await app.page.waitFor(`document.querySelector("#root").innerText.includes("This browser keeps nothing for this page")`);
  assert.equal(await app.page.evaluate(`document.querySelector("textarea")`), null);
  await app.page.screenshot(join(SHOTS, "letters-keeps-nothing.png"));
});
