// The laws of the toast host's machine: a notice is never lost to one that comes after it, never shown past its time.

import { test } from "node:test";
import assert from "node:assert/strict";
import toast from "../src/prosopon/toast";

// The `--m-toast` token, which the page's stylesheet gives.
const DWELL = 5000;

const act = (message: string): toast.Notice => ({ type: "Act", message, action: { label: "Undo", lasts: DWELL, onClick: () => undefined } })
const aside = (message: string): toast.Notice => ({ type: "Aside", message })
const said = (t: toast.T): string | undefined => toast.shown(t)?.message

test("an aside waits out an act's time, the newest aside wins, and what waited shows when the act ends", () => {
  let t = toast.step(toast.HIDDEN, { type: "Offered", notice: act("Finished"), at: 0 }, DWELL)
  t = toast.step(t, { type: "Offered", notice: aside("one"), at: 100 }, DWELL)
  t = toast.step(t, { type: "Offered", notice: aside("two"), at: 200 }, DWELL)
  assert.equal(said(t), "Finished")
  t = toast.step(t, { type: "Ended", at: 300 }, DWELL)
  assert.equal(said(t), "two")
  t = toast.step(t, { type: "Ended", at: 400 }, DWELL)
  assert.equal(said(t), undefined)
})

test("an act replaces what shows, and a notice offered after its time begins afresh", () => {
  let t = toast.step(toast.HIDDEN, { type: "Offered", notice: act("first"), at: 0 }, DWELL)
  t = toast.step(t, { type: "Offered", notice: act("second"), at: 10 }, DWELL)
  assert.equal(said(t), "second")
  t = toast.step(t, { type: "Offered", notice: aside("late"), at: 10 + DWELL + 1 }, DWELL)
  assert.equal(said(t), "late")
})
