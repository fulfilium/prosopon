// An element of a picture drawn by lines and areas, with its attributes.
export const svg = (name: string, attributes: Record<string, string>): SVGElement => {
  const node = document.createElementNS("http://www.w3.org/2000/svg", name)
  Object.entries(attributes).forEach(([key, value]) => node.setAttribute(key, value))
  return node
}
export default svg
