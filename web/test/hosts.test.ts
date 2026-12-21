// The laws of two hosts' machines: a press at a place a row left is no press until half a second has gone, and a notice
// is never lost to one that comes after it, never shown past its time.

import { test } from "node:test";
import assert from "node:assert/strict";
import stay from "../src/prosopon/stay";
import toast from "../src/prosopon/toast";

test("a press at or below where the list closed up is dropped inside the window, and taken after it or above it", () => {
  const moved = { at: 1000, top: 200 }
  assert.equal(stay.drops(moved, { at: 1000 + stay.WINDOW_MS - 1, top: 200 }), true)
  assert.equal(stay.drops(moved, { at: 1000 + stay.WINDOW_MS, top: 200 }), false)
  assert.equal(stay.drops(moved, { at: 1100, top: 199 }), false)
  assert.equal(stay.drops(null, { at: 1100, top: 300 }), false)
})

const act = (message: string): toast.Notice => ({ type: "Act", message, action: { label: "Undo", lasts: toast.DWELL_MS, onClick: () => undefined } })
const aside = (message: string): toast.Notice => ({ type: "Aside", message })
const said = (t: toast.T): string | undefined => toast.shown(t)?.message

test("an aside waits out an act's time, the newest aside wins, and what waited shows when the act ends", () => {
  let t = toast.step(toast.HIDDEN, { type: "Offered", notice: act("Finished"), at: 0 })
  t = toast.step(t, { type: "Offered", notice: aside("one"), at: 100 })
  t = toast.step(t, { type: "Offered", notice: aside("two"), at: 200 })
  assert.equal(said(t), "Finished")
  t = toast.step(t, { type: "Ended", at: 300 })
  assert.equal(said(t), "two")
  t = toast.step(t, { type: "Ended", at: 400 })
  assert.equal(said(t), undefined)
})

test("an act replaces what shows, and a notice offered after its time begins afresh", () => {
  let t = toast.step(toast.HIDDEN, { type: "Offered", notice: act("first"), at: 0 })
  t = toast.step(t, { type: "Offered", notice: act("second"), at: 10 })
  assert.equal(said(t), "second")
  t = toast.step(t, { type: "Offered", notice: aside("late"), at: 10 + toast.DWELL_MS + 1 })
  assert.equal(said(t), "late")
})
