// The laws of the toast host's circuit: a notice is never lost to one that comes after it, never shown past its time.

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

test("an act covers what shows, and a notice offered after its time begins afresh", () => {
  const plain: toast.Notice = { type: "Act", message: "refused" }
  let t = toast.step(toast.HIDDEN, { type: "Offered", notice: plain, at: 0 }, DWELL)
  t = toast.step(t, { type: "Offered", notice: act("second"), at: 10 }, DWELL)
  assert.equal(said(t), "second")
  assert.equal(said(toast.step(t, { type: "Ended", at: 20 }, DWELL)), undefined)
  t = toast.step(t, { type: "Offered", notice: aside("late"), at: 10 + DWELL + 1 }, DWELL)
  assert.equal(said(t), "late")
})

test("a button that another act covers comes back for the time that is left of it, and not after it", () => {
  const offered = (t: toast.T, notice: toast.Notice, at: number): toast.T => toast.step(t, { type: "Offered", notice, at }, DWELL)
  const two = offered(offered(toast.HIDDEN, act("first"), 0), act("second"), 10)
  const back = toast.step(two, { type: "Ended", at: 20 }, DWELL)
  assert.equal(said(back), "first")
  assert.equal(back.type === "Act" && back.shown.until, DWELL)
  assert.equal(said(toast.step(back, { type: "Ended", at: DWELL }, DWELL)), undefined)
  assert.equal(said(toast.step(two, { type: "Ended", at: 10 + DWELL }, DWELL)), undefined)
})

test("a withdrawn notice takes down itself alone, and lets the aside behind it be shown", () => {
  const first = act("first")
  const held = toast.step(toast.step(toast.HIDDEN, { type: "Offered", notice: first, at: 0 }, DWELL), { type: "Offered", notice: aside("moved"), at: 5 }, DWELL)
  assert.equal(said(toast.step(held, { type: "Withdrawn", notice: first, at: 10 }, DWELL)), "moved")
  const second = toast.step(held, { type: "Offered", notice: act("first"), at: 10 }, DWELL)
  const alone = toast.step(second, { type: "Withdrawn", notice: first, at: 20 }, DWELL)
  assert.equal(said(alone), "first")
  assert.equal(said(toast.step(alone, { type: "Ended", at: 30 }, DWELL)), "moved")
})
