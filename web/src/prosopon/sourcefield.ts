// A field of Typst source in the page: a textarea over its shaded copy, the completions at the caret, what the caret is on,
// and the last page that compiled. The machine (`crates/sourcefield`) decides what is shown; this host hands it what the
// reader does and what the worker answers, and performs the effects it returns. The worker is the page's (`sourcework.ts`, `away.ts`).

import type { SourceAnswer, SourceAsk, SourceEffect, SourceEvent, SourceKey, SourceReading, SourceStep } from "../wire/generated/sourcefield"
import grow from "./grow"
import names from "./names"

export namespace sourcefield {
  // The class `viewtree::export_machine!` makes of `sourcefield::SourceField`.
  export type Machine = { reading(): string; step(event: string): string; free(): void }

  // Answers an ask. It always answers: a worker that is slow or broken answers `Unanswered`.
  export type Worker = (ask: SourceAsk) => Promise<SourceAnswer>

  export type Options = {
    readonly machine: Machine
    readonly worker: Worker
    readonly source: string
    // Draws the last page that compiled into `into`. The default is a sandboxed frame that runs no script.
    readonly preview?: (html: string, into: HTMLElement) => void
  }

  const KEYS: Readonly<Record<string, SourceKey>> = {
    ArrowDown: "Down",
    ArrowUp: "Up",
    Enter: "Enter",
    Tab: "Tab",
    Escape: "Escape",
  }

  const el = <K extends keyof HTMLElementTagNameMap>(tag: K, className: string, attributes: Record<string, string> = {}): HTMLElementTagNameMap[K] => {
    const made = document.createElement(tag)
    made.className = names.of(className)
    for (const [name, value] of Object.entries(attributes)) made.setAttribute(name, value)
    return made
  }

  const framed = (html: string, into: HTMLElement): void => {
    const frame = into.querySelector("iframe") ?? into.appendChild(el("iframe", "sourcefield-page", { sandbox: "", title: "Preview" }))
    frame.srcdoc = html
  }

  const lines = (list: HTMLElement, words: readonly string[]): void => {
    list.replaceChildren(...words.map(w => Object.assign(document.createElement("li"), { textContent: w })))
    list.hidden = words.length === 0
  }

  // Builds the field into `root` and returns what stops it.
  export const mount = (root: HTMLElement, { machine, worker, source, preview = framed }: Options): (() => void) => {
    const shade = el("pre", "sourcefield-shade", { "aria-hidden": "true" })
    const text = el("textarea", "sourcefield-text", { "data-most": "12", spellcheck: "false", autocapitalize: "off", "aria-label": "Typst source", "aria-autocomplete": "list" })
    const menu = el("ul", "sourcefield-menu", { role: "listbox", "aria-label": "Completions" })
    const hover = el("p", "sourcefield-hover", { "aria-live": "polite" })
    const problems = el("ul", "sourcefield-problems", { role: "alert" })
    const dropped = el("ul", "sourcefield-dropped")
    const page = el("div", "sourcefield-preview")
    const editor = el("div", "sourcefield-editor")
    editor.append(shade, text)
    const entry = el("div", "sourcefield-entry")
    entry.append(editor, menu)
    // The notes go under the preview: their height changes as the person types, and nothing they read sits below them.
    root.replaceChildren(entry, page, hover, problems, dropped)
    root.classList.add(names.of("sourcefield"))

    let live = true
    const draw = (reading: SourceReading): void => {
      shade.replaceChildren(
        ...reading.runs.map(run => {
          const span = el("span", run.marked ? "sourcefield-marked" : "")
          if (run.tag !== null) span.dataset["tag"] = run.tag
          span.textContent = run.text
          return span
        }),
        // A source that ends in a line break needs a line under it, or the shade is a line shorter than the text.
        document.createTextNode("\n"),
      )
      menu.hidden = reading.menu === null
      menu.replaceChildren(
        ...(reading.menu?.items ?? []).map((item, i) => {
          const li = el("li", "sourcefield-item", { role: "option", "aria-selected": String(i === reading.menu?.chosen) })
          li.dataset["item"] = String(i)
          li.append(Object.assign(el("span", "sourcefield-label"), { textContent: item.label }))
          if (item.detail !== null) li.append(Object.assign(el("span", "sourcefield-detail"), { textContent: item.detail }))
          return li
        }),
      )
      hover.textContent = reading.hover
      hover.hidden = reading.hover === ""
      lines(problems, reading.problems)
      lines(dropped, reading.dropped)
      page.dataset["preview"] = reading.preview
    }

    const perform = (effect: SourceEffect): void => {
      switch (effect.type) {
        case "Frame":
          requestAnimationFrame(() => send({ type: "Framed" }))
          return
        case "Ask":
          answer(effect.ask)
          return
        case "Place":
          text.value = effect.source
          text.setSelectionRange(effect.caret, effect.caret)
          grow.fit(text)
          return
        case "Preview":
          preview(effect.html, page)
          return
      }
    }

    const send = (event: SourceEvent): void => {
      if (!live) return
      const step: SourceStep = JSON.parse(machine.step(JSON.stringify(event)))
      if (step.reading !== null) draw(step.reading)
      step.effects.forEach(perform)
    }

    // The machine keeps one compile out at a time, so the answers come back in the order they were asked.
    const answer = (ask: SourceAsk): void => void worker(ask).then(answered => send({ type: "Answered", answer: answered }))

    const caret = (): number => text.selectionStart
    const keyed = (key: SourceKey, e: KeyboardEvent): void => {
      // A key that moves in the menu is the menu's, or the page's when the menu is shut.
      const open = !menu.hidden
      if (key === "Complete" || open) e.preventDefault()
      send({ type: "Key", key, caret: caret() })
    }

    const unwatched = grow.watch(root)
    text.addEventListener("input", () => send({ type: "Input", source: text.value, caret: caret() }))
    text.addEventListener("keydown", e => {
      if (e.ctrlKey && e.key === " ") return keyed("Complete", e)
      const key = KEYS[e.key]
      if (key !== undefined && (!menu.hidden || key === "Escape")) keyed(key, e)
    })
    text.addEventListener("keyup", e => {
      if (e.key.startsWith("Arrow") && menu.hidden) send({ type: "Arrowed", caret: caret() })
    })
    text.addEventListener("click", () => send({ type: "Clicked", caret: caret() }))
    text.addEventListener("blur", () => send({ type: "Blurred" }))
    text.addEventListener("scroll", () => ((shade.scrollTop = text.scrollTop), (shade.scrollLeft = text.scrollLeft)))
    // Picking with the pointer must not blur the field first, or the menu closes before the pick.
    menu.addEventListener("pointerdown", e => {
      const item = e.target instanceof Element ? e.target.closest<HTMLElement>("[data-item]") : null
      if (item === null) return
      e.preventDefault()
      send({ type: "Picked", item: Number(item.dataset["item"]), caret: caret() })
    })

    text.value = source
    send({ type: "Opened", source })
    grow.fit(text)
    return () => {
      live = false
      unwatched()
      machine.free()
    }
  }
}
export default sourcefield
