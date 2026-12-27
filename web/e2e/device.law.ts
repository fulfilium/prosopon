/**
 * The law of what a device keeps (`web/src/prosopon/device.ts`) over generated orders, run in a page by
 * `device.test.ts`. A tab is a frame with its own copy of the code, and shutting a tab removes the frame, which ends its
 * writes where they are. The model is the relation that the keeps, replacements and forgettings make when they run one
 * after another; what the tabs were answered and shown must be what some such order gives.
 */

import type device from "../src/prosopon/device";
import type { Name, Named } from "../src/wire/generated/prosopon";
import { numbers } from "./numbers";

/** A thing by its number. The last is stored in several pieces. */
type Id = number;
const TEXTS = ["", "a", "b", "c", "d", "e", "long ".repeat(25000)];

type Rooted = { readonly root: Id; readonly rests: readonly Id[]; readonly instead: readonly Id[] };
type Op =
  | { readonly type: "Open" }
  | { readonly type: "Shut" }
  | { readonly type: "Forget" }
  /** `lent` are the rests it only names. `refused`: the browser refuses the next write of the tab as it ends. */
  | { readonly type: "Keep"; readonly roots: readonly Rooted[]; readonly lent: readonly Id[]; readonly refused: boolean }
  /** Each root is replaced by those of `by`, unless something replaced it before. */
  | { readonly type: "Replace"; readonly replaces: readonly { readonly root: Id; readonly by: readonly Rooted[] }[]; readonly refused: boolean };
/** How long after an op the next one comes: in the same task, after `then` tasks, or once every tab is answered. */
type Step = { readonly tab: number; readonly op: Op; readonly then: number | "Answered" | "Shown" };

const TABS = 2;

/** In a frame whose `refuses` is set, the next write ends as one that the browser cannot finish. */
const REFUSES = `
  window.refuses = false;
  const commits = IDBTransaction.prototype.commit;
  IDBTransaction.prototype.commit = function () {
    if (!refuses) return commits.call(this);
    refuses = false;
    this.abort();
  };
`;

const generated = (below: (n: number) => number): readonly Step[] => {
  const ids = (most: number): Id[] => [...new Set(Array.from({ length: below(most + 1) }, () => below(TEXTS.length)))];
  const op = (): Op => {
    const drawn = below(16);
    if (drawn < 3) return { type: "Open" };
    if (drawn === 3) return { type: "Forget" };
    if (drawn === 4) return { type: "Shut" };
    const refused = below(12) === 0;
    const rooted = (instead: readonly Id[]): Rooted => ({ root: below(TEXTS.length), rests: ids(3), instead });
    if (drawn > 11) {
      const by = (): Rooted[] => Array.from({ length: below(3) }, () => rooted([]));
      return { type: "Replace", replaces: Array.from({ length: below(3) }, () => ({ root: below(TEXTS.length), by: by() })), refused };
    }
    const roots = Array.from({ length: below(3) }, () => rooted(ids(2)));
    const lent = below(2) === 0 ? [] : roots.flatMap(({ rests }) => rests).filter(id => below(2) === 0 && !roots.some(({ root }) => root === id));
    return { type: "Keep", roots, lent, refused };
  };
  const then = (): Step["then"] => ([0, 0, 1, 2, 5, "Answered", "Shown"] as const)[below(7)]!;
  return Array.from({ length: 3 + below(10) }, () => ({ tab: below(TABS), op: op(), then: then() }));
};

/** What an op was answered; `Unsaid` when its tab ended first, so it may have been done or not. */
type Answer = { readonly type: "Unsaid" } | { readonly type: "Said"; readonly keeping: string } | { readonly type: "Held"; readonly held: string };
type Asked = { readonly tab: number; readonly op: Op; answer: Answer };

/** The model: which roots name what since which forgetting, and the forgetting that each tab opened after. */
type State = { readonly age: number; readonly edges: ReadonlySet<string>; readonly tabs: readonly number[] };
const edge = (root: Id, thing: Id): string => `${root} ${thing}`;
const listed = (ids: Iterable<Id>): string => [...new Set(ids)].sort((a, b) => a - b).join();
const put = (of: readonly number[], at: number, value: number): readonly number[] => of.map((was, n) => (n === at ? value : was));
const drawn = (edges: Iterable<string>): string => [...edges].sort().join();
const image = ({ edges }: Pick<State, "edges">): readonly Id[] => [...edges].map(e => Number(e.split(" ")[1]));
const key = ({ age, edges, tabs }: State): string => `${age}|${drawn(edges)}|${tabs.join()}`;

/** The states after `asked`, if it is done next; none if it could not then be answered as it was. */
const after = (state: State, { tab, op, answer }: Asked): readonly State[] => {
  switch (op.type) {
    case "Shut":
      return [state];
    case "Open":
      if (answer.type === "Unsaid") return [state];
      if (answer.type !== "Held" || answer.held !== listed(image(state))) return [];
      return [{ ...state, tabs: put(state.tabs, tab, state.age) }];
    case "Forget": {
      const forgot = { ...state, age: state.age + 1, edges: new Set<string>() };
      if (answer.type === "Unsaid") return [state, forgot];
      if (answer.type !== "Said") return [];
      return answer.keeping === "Kept" ? [forgot] : answer.keeping === "Barred" ? [state] : [];
    }
    case "Keep": {
      const current = state.tabs[tab] === state.age;
      const there = new Set(image(state));
      const lacks = op.lent.some(id => !there.has(id));
      const edges = new Set([...state.edges].filter(e => !op.roots.some(({ instead }) => instead.includes(Number(e.split(" ")[0])))));
      for (const { root, rests } of op.roots) for (const id of [root, ...rests]) edges.add(edge(root, id));
      const kept = current && !lacks ? [{ ...state, edges }] : [];
      if (answer.type === "Unsaid") return [state, ...kept];
      if (answer.type !== "Said") return [];
      switch (answer.keeping) {
        case "Kept": return op.roots.length === 0 ? [state] : kept;
        case "Lacks": return current && lacks ? [state] : [];
        case "Barred": return [state];
        default: return [];
      }
    }
    case "Replace": {
      const edges = new Set(state.edges);
      for (const { root, by } of op.replaces) {
        if (!edges.has(edge(root, root))) continue;
        for (const e of [...edges]) if (Number(e.split(" ")[0]) === root) edges.delete(e);
        for (const { root: next, rests } of by) for (const id of [next, ...rests]) edges.add(edge(next, id));
      }
      const replaced = state.tabs[tab] === state.age ? [{ ...state, edges }] : [];
      if (answer.type === "Unsaid") return [state, ...replaced];
      if (answer.type !== "Said") return [];
      return answer.keeping === "Barred" || op.replaces.length === 0 ? [state] : answer.keeping === "Kept" ? replaced : [];
    }
  }
};

/** The states after all of `queues`, each in its own order and in any order with the others. What was not said may come later still, or never. */
const outcomes = (from: readonly State[], queues: readonly (readonly Asked[])[]): readonly State[] => {
  const seen = new Set<string>();
  const ends = new Map<string, State>();
  const walk = (state: State, places: readonly number[]): void => {
    const at = `${key(state)}@${places.join()}`;
    if (seen.has(at)) return;
    seen.add(at);
    if (places.every((place, n) => place === queues[n]!.length)) ends.set(key(state), state);
    places.forEach((place, n) => {
      const next = queues[n]![place];
      if (next !== undefined) for (const then of after(state, next)) walk(then, put(places, n, place + 1));
    });
  };
  for (const state of from) walk(state, queues.map(() => 0));
  return [...ends.values()];
};

type Tab = {
  readonly frame: HTMLIFrameElement;
  readonly kept: Promise<device.T>;
  readonly shown: Set<Id>;
  readonly ended: Promise<void>;
  readonly end: () => void;
  opened: boolean;
  over: boolean;
};

const tasks = async (count: number): Promise<void> => {
  for (let n = 0; n < count; n++) await new Promise<void>(done => {
    const { port1, port2 } = new MessageChannel();
    port1.onmessage = () => (port1.close(), done());
    port2.postMessage(null);
  });
};

const got = <V>(request: IDBRequest<V>): Promise<V> =>
  new Promise((done, failed) => {
    request.onsuccess = () => done(request.result);
    request.onerror = () => failed(request.error);
  });

/** Runs `cases` orders from `seed` on; answers with the first that breaks the law. `code` defines `kept.device` in a frame. */
const run = async (code: string, seed: number, cases: number): Promise<string | null> => {
  const things = await Promise.all(TEXTS.map(async (text): Promise<Named> => {
    const hash = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(text));
    return { name: btoa(String.fromCharCode(...new Uint8Array(hash))), thing: btoa(text) };
  }));
  const byThing = new Map(things.map(({ thing }, id) => [thing, id]));
  const byName = new Map<Name, Id>(things.map(({ name }, id) => [name, id]));
  /** A thing that is not whole is none of them. */
  const idOf = (of: ReadonlyMap<string, Id>, what: string): Id => of.get(what) ?? -1;
  const source = URL.createObjectURL(new Blob([code], { type: "text/javascript" }));

  const opens = async (name: string): Promise<Tab> => {
    const frame = document.createElement("iframe");
    frame.srcdoc = `<script>${REFUSES}</script><script src="${source}"></script>`;
    const loaded = new Promise(done => (frame.onload = done));
    document.body.append(frame);
    await loaded;
    let end = (): void => {};
    const ended = new Promise<void>(done => (end = done));
    const shown = new Set<Id>();
    const inside = frame.contentWindow as unknown as { kept: { device: typeof device } };
    const tab: Tab = { frame, shown, ended, end, opened: false, over: false, kept: inside.kept.device.open(name, () => { tab.over = true; end(); }) };
    void tab.kept.then(kept => {
      if (kept.held.type === "Barred") return;
      kept.held.things.forEach(thing => shown.add(idOf(byThing, thing)));
      tab.opened = true;
      kept.hear(({ things: came, gone }) => {
        came.forEach(thing => shown.add(idOf(byThing, thing)));
        gone.forEach(of => shown.delete(idOf(byName, of)));
      });
    });
    return tab;
  };

  /** The bytes that are on the device, and which roots name what, whatever the mark. */
  const onDevice = async (name: string): Promise<{ readonly bytes: string; readonly named: string; readonly relation: string }> => {
    const db = await got(indexedDB.open(`kept ${name}`));
    const tx = db.transaction(["things", "mark"]);
    const [bytes, keys] = await Promise.all([got(tx.objectStore("things").getAllKeys()), got(tx.objectStore("mark").getAllKeys())]);
    db.close();
    const edges = new Set(keys.flatMap(of => (Array.isArray(of) ? [edge(idOf(byName, of[1] as Name), idOf(byName, of[2] as Name))] : [])));
    return { bytes: listed((bytes as string[][]).map(([, of]) => idOf(byName, of!))), named: listed(image({ edges })), relation: drawn(edges) };
  };

  /** What is wrong with the order `steps`, if anything is. */
  const tried = async (name: string, steps: readonly Step[]): Promise<string | null> => {
    const tabs: (Tab | null)[] = Array.from({ length: TABS }, () => null);
    let states: readonly State[] = [{ age: 0, edges: new Set(), tabs: tabs.map(() => -1) }];
    /** One queue for each tab, and one for each op that was never answered. */
    let queues: Asked[][] = tabs.map(() => []);
    let unsaid: Asked[][] = [];
    let waiting: Promise<void>[] = [];
    let clean = true;
    let [refusals, barred] = [0, 0];

    const shut = (tab: Tab): void => {
      tab.over = true;
      tab.end();
      tab.frame.remove();
    };
    const settled = async (): Promise<void> => {
      await Promise.all(waiting);
      const lost = queues.flat().filter(({ op, answer }) => answer.type === "Unsaid" && op.type !== "Open");
      states = outcomes(states, [...queues.map(queue => queue.filter(asked => !lost.includes(asked))), ...unsaid, ...lost.map(asked => [asked])]);
      // Copies: a tab that is starting again may still answer, after this round was judged.
      unsaid = [...unsaid, ...lost.map(({ tab, op }): Asked[] => [{ tab, op, answer: { type: "Unsaid" } }])];
      if (lost.length > 0) clean = false;
      queues = tabs.map(() => []);
      waiting = [];
    };
    /** Whether every open tab comes to show what `held` says of some state. */
    const shows = async (is: () => Promise<boolean>): Promise<boolean> => {
      const until = performance.now() + 4000;
      for (;;) {
        tabs.forEach((tab, n) => {
          if (tab === null) return;
          if (tab.over) {
            shut(tab);
            tabs[n] = null;
          } else tab.frame.contentDocument?.dispatchEvent(new Event("visibilitychange"));
        });
        if (await is()) return true;
        if (performance.now() > until) return false;
        await tasks(1);
      }
    };
    const open = (): readonly Tab[] => tabs.filter(tab => tab !== null);

    const ask = async (n: number, op: Op): Promise<void> => {
      const asked: Asked = { tab: n, op, answer: { type: "Unsaid" } };
      const before = tabs[n]!;
      if (op.type === "Open") {
        if (before !== null) {
          if (!before.over) return;
          shut(before);
        }
        const tab = await opens(name);
        tabs[n] = tab;
        queues[n]!.push(asked);
        waiting.push(Promise.race([tab.ended, tab.kept.then(async kept => {
          asked.answer = { type: "Held", held: kept.held.type === "Barred" ? "barred" : listed(kept.held.things.map(thing => idOf(byThing, thing))) };
        })]));
        return;
      }
      if (before === null) return;
      if (op.type === "Shut") {
        shut(before);
        tabs[n] = null;
        clean = false;
        return;
      }
      if (before.over) return;
      queues[n]!.push(asked);
      const said = (keeping: string): void => {
        // Nobody hears an answer in a tab that is shut, though the code of its frame may still get one.
        if (!before.frame.isConnected) return;
        asked.answer = { type: "Said", keeping };
        if (keeping === "Barred") barred++;
      };
      const act = (kept: device.T): Promise<void> => {
        if (op.type === "Forget") return kept.forget().then(said);
        if (op.refused) {
          (before.frame.contentWindow as unknown as { refuses: boolean }).refuses = true;
          refusals++;
        }
        const rooted = ({ root, instead }: Rooted) => ({ thing: things[root]!, whose: "Person" as const, instead: instead.map(id => things[id]!.name) });
        const answered = op.type === "Keep"
          ? kept.keep(op.roots.map(of => ({ ...rooted(of), rests: of.rests.map(id => (op.lent.includes(id) ? things[id]!.name : things[id]!)) })))
          : kept.replace(op.replaces.map(({ root, by }) => ({ root: things[root]!.name, by: by.map(of => ({ ...rooted(of), rests: of.rests.map(id => things[id]!) })) })));
        return answered.then(said);
      };
      // A program starts once its tab has opened, and then asks in one task.
      const answered = (before.opened ? before.kept.then(act) : before.kept.then(kept => (before.over ? undefined : act(kept)))
        // The code of a removed frame may go on, and then it has no globals.
      ).catch((x: unknown) => {
        if (before.frame.isConnected) throw x;
      });
      waiting.push(op.type === "Forget" ? Promise.race([answered, before.ended.then(() => tasks(20))]) : Promise.race([answered, before.ended]));
    };

    for (const { tab, op, then } of steps) {
      await ask(tab, op);
      if (typeof then === "number") {
        await tasks(then);
        continue;
      }
      await settled();
      if (states.length === 0) return "no order of what was asked gives these answers";
      if (then === "Shown" && !(await shows(async () => states.some(state => open().every(({ shown }) => listed(shown) === listed(image(state)))))))
        return `the tabs show ${open().map(({ shown }) => listed(shown)).join(" and ")}; the roots name ${states.map(state => listed(image(state))).join(" or ")}`;
    }
    await settled();
    if (states.length === 0) return "no order of what was asked gives these answers";
    if (barred > refusals) return `${barred} writes were refused, and the browser refused ${refusals}`;
    if (clean && open().length > 0) {
      const { bytes, named } = await onDevice(name);
      if (bytes !== named) return `every keep was answered; the device has the bytes of ${bytes}, and the roots name ${named}`;
    }
    // One more opening, which clears what a tab that was shut left behind.
    const last = await opens(name);
    tabs.push(last);
    await last.kept;
    let seen = "";
    const same = await shows(async () => {
      const { bytes, named, relation } = await onDevice(name);
      seen = `the device has the bytes of ${bytes}; root and thing: ${relation}; the tabs show ${open().map(({ shown }) => listed(shown)).join(" and ")}; it should be ${states.map(({ edges }) => drawn(edges)).join(" or ")}`;
      return bytes === named && open().every(({ shown }) => listed(shown) === named) && states.some(({ edges }) => drawn(edges) === relation);
    });
    open().forEach(shut);
    return same ? null : seen;
  };

  for (let n = seed; n < seed + cases; n++) {
    const steps = generated(numbers(n));
    const name = `law ${n}`;
    const wrong = await tried(name, steps);
    if (wrong !== null) return `order ${n}: ${wrong}\n${steps.map(step => JSON.stringify(step)).join("\n")}`;
    indexedDB.deleteDatabase(`kept ${name}`);
  }
  return null;
};

Object.assign(window, { law: { run } });
