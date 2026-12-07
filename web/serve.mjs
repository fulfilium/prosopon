// Serves a built application (`web/run.sh <app> build`): `node serve.mjs <dir> [<address>]`. The address is a port, which
// is served on this machine's loopback, or `<host>:<port>` (a bracketed host for IPv6) to serve on another address, such
// as a private network's. It is never served on every interface unless the address says so. Port 0 takes any free port.
// It prints the address it serves, as one line.

import { createServer } from "node:http"
import { readFile } from "node:fs/promises"
import { extname, join, normalize, resolve, sep } from "node:path"

const [dir, address = "8788"] = process.argv.slice(2)
const listening = /^(?:(?<host>[^:[\]]+|\[[^\]]+\]):)?(?<port>\d+)$/.exec(address)?.groups
if (dir === undefined || listening === undefined) {
  console.error("usage: node serve.mjs <dir> [<port> | <host>:<port>]")
  process.exit(64)
}
const { host = "127.0.0.1", port } = listening
const base = resolve(dir)
const TYPES = { ".html": "text/html", ".js": "text/javascript", ".mjs": "text/javascript", ".wasm": "application/wasm", ".ttf": "font/ttf", ".typ": "text/plain; charset=utf-8" }

createServer(async (request, response) => {
  const path = normalize(decodeURIComponent(new URL(request.url ?? "/", "http://localhost").pathname))
  const file = resolve(join(base, path.endsWith("/") ? `${path}index.html` : path))
  if (!file.startsWith(base + sep)) return void response.writeHead(403).end()
  try {
    const body = await readFile(file)
    response.writeHead(200, { "content-type": TYPES[extname(file)] ?? "application/octet-stream" }).end(body)
  } catch {
    response.writeHead(404).end("not found")
  }
}).listen(Number(port), host.replace(/^\[(.*)\]$/, "$1"), function () {
  console.log(`http://${host}:${this.address().port}/`)
})
