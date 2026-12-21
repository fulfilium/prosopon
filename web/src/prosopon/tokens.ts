// The look's tokens as the page's stylesheet has them (`tokens.css`).

export namespace tokens {
  // A time token in ms: the stylesheet writes it in `ms`, or in `s` (and `0s` with reduced motion).
  export const ms = (name: `--m-${string}`): number => {
    const t = getComputedStyle(document.documentElement).getPropertyValue(name).trim()
    return t.endsWith("ms") ? parseFloat(t) : parseFloat(t) * 1000
  }
}
export default tokens
