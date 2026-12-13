// The law of the host's announcements: the same words twice in a row are said once, and a reset forgets the last words.

import { test } from "node:test";
import assert from "node:assert/strict";
import announce from "../src/prosopon/announce";

type Politeness = "Polite" | "Assertive";
type Step = { readonly type: "Say"; readonly words: string; readonly politeness: Politeness } | { readonly type: "Reset" };

// A small deterministic generator, so a failing sequence is the same on every run.
const random = (seed: number) => {
  let state = seed;
  return (below: number): number => {
    state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
    return state % below;
  };
};

// Three words, so that repeats are common.
const sequence = (next: (below: number) => number): Step[] =>
  Array.from({ length: next(30) }, (): Step =>
    next(5) === 0 ? { type: "Reset" } : { type: "Say", words: ["a", "b", "c"][next(3)] ?? "a", politeness: next(2) === 0 ? "Polite" : "Assertive" });

test("over any sequence of verbs and resets, each verb is said unless it repeats the verb before it since the last reset", () => {
  const next = random(7);
  for (let run = 0; run < 500; run++) {
    const steps = sequence(next);
    const said: [Politeness, string][] = [];
    const speech = announce.announcer({ Polite: (w) => said.push(["Polite", w]), Assertive: (w) => said.push(["Assertive", w]) });
    const expected: [Politeness, string][] = [];
    let before: string | undefined;
    for (const step of steps) {
      if (step.type === "Reset") {
        speech.reset();
        before = undefined;
      } else {
        speech.say(step.words, step.politeness);
        if (step.words !== before) expected.push([step.politeness, step.words]);
        before = step.words;
      }
    }
    assert.deepEqual(said, expected, JSON.stringify(steps));
  }
});
