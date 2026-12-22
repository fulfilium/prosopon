import { test } from "node:test"
import assert from "node:assert/strict"
import writes from "../src/prosopon/writes"

test("every open page is told of a write made on any of them, and one that opens later is told of it too", () => {
  const heard: string[] = []
  const gone = writes.hear(object => heard.push(`first ${object}`))
  writes.wrote("w")
  writes.hear(object => heard.push(`later ${object}`))
  gone()
  writes.wrote("x")
  assert.deepEqual(heard, ["first w", "later w", "later x"])
})
