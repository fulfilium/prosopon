// An instant in words, as the reader's own browser writes it: their zone, with its changes of the clocks as they were
// then, and their language. The year is said only when it is not this one.

export function instant(e: Element, millis: string): void {
  const at = new Date(Number(millis))
  if (Number.isNaN(at.getTime())) return void (e.textContent = "")
  const year = at.getFullYear() === new Date().getFullYear() ? undefined : "numeric"
  e.setAttribute("datetime", at.toISOString())
  e.textContent = at.toLocaleString(undefined, { weekday: "short", day: "numeric", month: "short", year, hour: "2-digit", minute: "2-digit" })
}
