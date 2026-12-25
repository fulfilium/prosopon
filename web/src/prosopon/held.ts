// Parts that have a past. A canvas picture is a function of its props, so made again it is the same picture. A film is
// not: it has a time, and what it has loaded. `held` makes such a part one element for as long as a person can come back
// to the place it stands at: drawn again there, it is the element that was taken out. The place is the browser's own, an
// entry of its history, and what the browser cannot go back to, or forward to, holds nothing.

import type host from "./host"

type Place = NavigationHistoryEntry | null
// A part out of the page, the place it was left at, and what the view calls it.
type Away = { readonly node: Node; readonly place: Place; readonly kind: string; readonly key: string }

// `most` is how many parts are held at once, for the memory of a phone. Past it the one left longest ago is let go.
export const held = (parts: host.Parts, most: number): host.Parts => {
  // The place where each part in the page was last seen.
  const seen = new Map<Node, Place>()
  let away: readonly Away[] = []
  // The browser gives -1 to an entry that was replaced, or cut off by a link followed after going back.
  const lost = (place: Place): boolean => place === null || place.index === -1
  const letGo = (leaves: (a: Away, at: number) => boolean): void => {
    const [out, stay] = [away.filter(leaves), away.filter((a, at) => !leaves(a, at))]
    away = stay
    for (const { node, kind, key } of out) parts.gone(node, kind, key)
  }
  // The page draws the new place after this, so a part that it then takes out was left at the place before.
  navigation.addEventListener("currententrychange", e => {
    // Only the state of the entry changed.
    if (e.navigationType === null) return
    for (const node of seen.keys()) seen.set(node, e.from)
    letGo(a => lost(a.place))
  })
  return {
    draw: (kind, key, props) => {
      const place = navigation.currentEntry
      // Two parts of one name at one place come back in the order they left.
      const back = away.find(a => a.place === place && a.kind === kind && a.key === key)
      away = away.filter(a => a !== back)
      const again = back !== undefined && parts.refresh(back.node, kind, key, props)
      if (back !== undefined && !again) parts.gone(back.node, kind, key)
      const node = again ? back.node : parts.draw(kind, key, props)
      seen.set(node, place)
      return node
    },
    refresh: parts.refresh,
    gone: (node, kind, key) => {
      const place = seen.get(node)!
      seen.delete(node)
      // A part that goes while its place stays was taken out by the view.
      if (place === navigation.currentEntry || lost(place)) return parts.gone(node, kind, key)
      away = [...away, { node, place, kind, key }]
      letGo((_, at) => at < away.length - most)
    },
  }
}
export default held
