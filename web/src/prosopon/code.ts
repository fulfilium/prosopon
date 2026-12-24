// A code for a camera, drawn from what `components::code` holds: the side in modules, a space, and the path of the dark
// modules. Its colours are fixed, since a camera wants dark on light in either theme.
export function code(e: Element, drawn: string): void {
  const space = drawn.indexOf(" ")
  const [side, dark] = [drawn.slice(0, space), drawn.slice(space + 1)]
  const make = (name: string, attributes: Record<string, string>): SVGElement => {
    const node = document.createElementNS("http://www.w3.org/2000/svg", name)
    Object.entries(attributes).forEach(([key, value]) => node.setAttribute(key, value))
    return node
  }
  const picture = make("svg", { viewBox: `0 0 ${side} ${side}`, "shape-rendering": "crispEdges", "aria-hidden": "true" })
  picture.append(make("path", { fill: "#fff", d: `M0 0h${side}v${side}H0z` }), make("path", { fill: "#000", d: dark }))
  e.replaceChildren(picture)
}
