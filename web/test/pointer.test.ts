// The edge's parse of the browser's events into the sum the gesture machine hears (`crates/components/src/gesture.rs`).

import { test } from "node:test";
import assert from "node:assert/strict";
import pointer from "../src/prosopon/pointer";

const at = { pointerId: 3, button: 0, clientX: 10.5, clientY: 20, timeStamp: 1234.6 };

test("a pointer's down, move and up are parsed with its id, place and whole milliseconds", () => {
  assert.deepEqual(pointer.parse({ type: "pointerdown", ...at }), { type: "Down", pointer: 3, x: 10.5, y: 20, ms: 1235 });
  assert.deepEqual(pointer.parse({ type: "pointermove", ...at, button: -1 }), { type: "Move", pointer: 3, x: 10.5, y: 20, ms: 1235 });
  assert.deepEqual(pointer.parse({ type: "pointerup", ...at }), { type: "Up", pointer: 3, x: 10.5, y: 20, ms: 1235 });
});

test("a cancel and a scroll are parsed, and another button of the mouse is not a press", () => {
  assert.deepEqual(pointer.parse({ type: "pointercancel", pointerId: 3 }), { type: "Cancel", pointer: 3 });
  assert.deepEqual(pointer.parse({ type: "scroll" }), { type: "Scroll" });
  assert.equal(pointer.parse({ type: "pointerdown", ...at, button: 2 }), null);
});

test("Enter and Space press, a repeat is told as one, and no other key is heard", () => {
  assert.deepEqual(pointer.parse({ type: "keydown", key: "Enter", repeat: false }), { type: "Key", key: "Enter", held: "Fresh" });
  assert.deepEqual(pointer.parse({ type: "keydown", key: " ", repeat: true }), { type: "Key", key: "Space", held: "Repeating" });
  assert.equal(pointer.parse({ type: "keydown", key: "a", repeat: false }), null);
});
