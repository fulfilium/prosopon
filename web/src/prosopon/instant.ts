// An instant in words, as the reader's own browser writes it: their zone, with its changes of the clocks as they were
// then, and their language. The year is said only when it is not this one.

// Each kept for the life of the page, since to make one costs far more than to use it.
const SAID = { weekday: "short", day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" } as const
const THIS_YEAR = new Intl.DateTimeFormat(undefined, SAID)
const ANOTHER_YEAR = new Intl.DateTimeFormat(undefined, { ...SAID, year: "numeric" })

export function instant(e: Element, millis: string): void {
  const at = new Date(Number(millis))
  if (Number.isNaN(at.getTime())) return void (e.textContent = "")
  e.setAttribute("datetime", at.toISOString())
  const format = at.getFullYear() === new Date().getFullYear() ? THIS_YEAR : ANOTHER_YEAR
  e.textContent = format.format(at)
}
