// Parts that have a past. A canvas picture is a function of its props, so made again it is the same picture. A film is
// not: it has a time, and what it has loaded. `held` makes such a part one element for as long as a person can come back
// to a place where it stood: drawn again there, it is the element that was taken out. The place is the browser's own, an
// entry of its history, and what the browser cannot go back to, or forward to, holds nothing. In a frame that has an
// origin of its own the browser names no entry, so nothing is held there.

import type host from "./host"

// `places` are the entries at which it stood when the person last left them.
type Part = { readonly node: Node; readonly kind: string; readonly key: string; readonly places: readonly NavigationHistoryEntry[] }

const without = (p: Part, place: NavigationHistoryEntry | null): Part => ({ ...p, places: p.places.filter(x => x !== place) })

// `most` is how many parts are held at once, for the memory of a phone. Past it the one that went longest ago is let go.
// The place that the person has just left keeps all it had: the page had them all in memory a moment before.
export const held = (parts: host.Parts, most: number): host.Parts => {
  // The parts in the page, and those that went.
  let here: readonly Part[] = []
  let away: readonly Part[] = []
  let left: NavigationHistoryEntry | null = null
  const letGo = (): void => {
    const all = away
    // The browser gives -1 to an entry that was replaced, or cut off by a link followed after going back.
    const stays = (p: Part, at: number): boolean =>
      p.places.some(place => place.index !== -1) && (at >= all.length - most || p.places.some(place => place === left))
    away = all.filter(stays)
    for (const { node, kind, key } of all.filter((p, at) => !stays(p, at))) parts.gone(node, kind, key)
  }
  // The page draws the new place after this, so what is in the page now is what stood at the place before.
  navigation.addEventListener("currententrychange", e => {
    // Only the state of the entry changed.
    if (e.navigationType === null) return
    const from = e.from
    left = from
    here = here.map(p => ({ ...p, places: [...without(p, from).places, from] }))
    away = away.map(p => without(p, from))
    letGo()
  })
  return {
    draw: (kind, key, props) => {
      // The view does not tell two parts of one name at one place apart, so either may get the past of the other.
      const back = away.find(p => p.kind === kind && p.key === key && p.places.some(place => place === navigation.currentEntry))
      away = away.filter(p => p !== back)
      const again = back !== undefined && parts.refresh(back.node, kind, key, props)
      if (back !== undefined && !again) parts.gone(back.node, kind, key)
      const part = again ? back : { node: parts.draw(kind, key, props), kind, key, places: [] }
      here = [...here, part]
      return part.node
    },
    refresh: parts.refresh,
    // The place where the person is does not hold what the view takes out of it.
    gone: node => {
      away = [...away, ...here.filter(p => p.node === node).map(p => without(p, navigation.currentEntry))]
      here = here.filter(p => p.node !== node)
      letGo()
    },
  }
}
export default held
