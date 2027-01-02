import svg from "./svg"

// A code for a camera, drawn from what `components::code` holds: the side in modules, a space, and the path of the dark
// modules. Its colours are fixed, since a camera wants dark on light in either theme.
export function code(e: Element, drawn: string): void {
  const space = drawn.indexOf(" ")
  const [side, dark] = [drawn.slice(0, space), drawn.slice(space + 1)]
  const picture = svg("svg", { viewBox: `0 0 ${side} ${side}`, "shape-rendering": "crispEdges", "aria-hidden": "true" })
  picture.append(svg("path", { fill: "#fff", d: `M0 0h${side}v${side}H0z` }), svg("path", { fill: "#000", d: dark }))
  e.replaceChildren(picture)
}
