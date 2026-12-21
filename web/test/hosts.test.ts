// The laws of the toast host's machine: a notice is never lost to one that comes after it, never shown past its time.

import { test } from "node:test";
import assert from "node:assert/strict";
import toast from "../src/prosopon/toast";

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
