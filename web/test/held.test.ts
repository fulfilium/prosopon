// The laws of `held`, over random walks through a browser's history: a part drawn again at a place that the person came
// back to is the same element, and a place that is no longer in the history holds nothing.

import { test } from "node:test"
import assert from "node:assert/strict"
import { held } from "../src/prosopon/held"
import type host from "../src/prosopon/host"
import random from "./random"

// Where two places have one layout, the painter leaves what is in both as it is.
type Entry = { index: number; readonly names: readonly string[]; readonly layout: number }

// As much of the browser's history as `held` reads.
class Entries extends EventTarget {
  entries: Entry[]
  currentEntry: Entry
  constructor(first: Entry) {
    super()
    this.entries = [first]
    this.currentEntry = first
  }
  private change(to: Entry, entries: Entry[], navigationType: string): void {
    const from = this.currentEntry
    for (const e of this.entries) e.index = entries.indexOf(e)
    this.entries = entries
    this.currentEntry = to
    this.dispatchEvent(Object.assign(new Event("currententrychange"), { from, navigationType }))
  }
  push(to: Entry): void {
    this.change(to, [...this.entries.slice(0, to.index), to], "push")
  }
  replace(to: Entry): void {
    this.change(to, this.entries.map(e => (e.index === to.index ? to : e)), "replace")
  }
  traverse(to: Entry): void {
    this.change(to, this.entries, "traverse")
  }
}

type Part = { readonly name: string; readonly props: string }

const page = (first: Entry, most: number) => {
  const history = new Entries(first)
  Object.assign(globalThis, { navigation: history })
  const live = new Set<Part>()
  const own: host.Parts = {
    draw: (_, name, props) => {
      const part: Part = { name, props }
      live.add(part)
      return part as unknown as Node
    },
    // Props that are refused, as a film that did not load refuses.
    refresh: (_, __, ___, props) => props !== "anew",
    gone: node => assert.ok(live.delete(node as unknown as Part), "a part is let go once"),
  }
  const parts = held(own, most)
  let drawn = new Map<string, Node>()
  // As a page does after the browser moved: the new view is drawn, then the old one is taken out, or the other way round.
  // `stays` names what the painter leaves as it is.
  const show = (outFirst: boolean, props = "", stays: readonly string[] = []) => {
    const old = drawn
    const out = () => old.forEach((node, name) => stays.includes(name) || parts.gone(node, "film", name))
    if (outFirst) out()
    drawn = new Map(history.currentEntry.names.map(name => [name, (stays.includes(name) ? old.get(name) : undefined) ?? parts.draw("film", name, props)]))
    if (!outFirst) out()
    return drawn
  }
  return { history, live, show, drawn: () => drawn }
}

const names = [[], ["tide"], ["tide", "dunes"], ["dunes"]] as const

test("over any walk, what the history can reach holds its parts, and nothing else does", () => {
  const next = random(3)
  for (let run = 0; run < 300; run++) {
    const entry = (index: number): Entry => ({ index, names: names[next(names.length)] ?? [], layout: next(2) })
    const { history, live, show, drawn } = page(entry(0), Infinity)
    show(false)
    const last = new Map<Entry, Map<string, Node>>()
    for (let step = 0; step < 30; step++) {
      const here = history.currentEntry
      const to = history.entries[next(history.entries.length)] ?? here
      const how = next(4)
      if (how === 0) history.push(entry(here.index + 1))
      else if (how === 1) history.replace(entry(here.index))
      else if (to === here) continue
      else history.traverse(to)
      const old = drawn()
      const both = history.currentEntry.layout === here.layout ? history.currentEntry.names.filter(name => old.has(name)) : []
      last.set(here, old)
      const now = show(next(2) === 0, "", both)
      const before = last.get(history.currentEntry)
      if (before !== undefined) for (const [name, node] of now) assert.equal(node, both.includes(name) ? old.get(name) : before.get(name))
      const reached = history.entries.flatMap(e => [...((e === history.currentEntry ? now : last.get(e))?.values() ?? [])])
      const stood = before === undefined ? [] : [...before.values()]
      assert.deepEqual(new Set<unknown>([...reached, ...stood]), new Set<unknown>(live))
    }
  }
})

test("past the most, the part left longest ago is let go", () => {
  const { history, live, show } = page({ index: 0, names: ["0"], layout: 0 }, 2)
  show(false)
  for (let index = 1; index < 5; index++) {
    history.push({ index, names: [`${index}`], layout: 0 })
    show(false)
  }
  assert.deepEqual([...live].map(p => p.name), ["2", "3", "4"])
})

test("the place just left holds all its parts, until the next is left", () => {
  const { history, live, show } = page({ index: 0, names: ["0", "1", "2"], layout: 0 }, 2)
  const there = history.currentEntry
  const first = show(false)
  history.push({ index: 1, names: [], layout: 0 })
  show(false)
  assert.equal(live.size, 3)
  history.push({ index: 2, names: [], layout: 0 })
  assert.deepEqual([...live].map(p => p.name), ["1", "2"])
  history.traverse(there)
  assert.equal(show(false).get("2"), first.get("2"))
})

test("a part that the view takes out while its place stays is let go", () => {
  const { live, show } = page({ index: 0, names: ["tide"], layout: 0 }, 2)
  show(false)
  const first = [...live]
  show(true)
  assert.equal(live.size, 1)
  assert.notEqual([...live][0], first[0])
})

test("a held part that refuses its props is let go and drawn anew", () => {
  const { history, live, show } = page({ index: 0, names: ["tide"], layout: 0 }, 2)
  const there = history.currentEntry
  show(false)
  history.push({ index: 1, names: [], layout: 0 })
  show(false)
  history.traverse(there)
  show(false, "anew")
  assert.deepEqual([...live], [{ name: "tide", props: "anew" }])
})
