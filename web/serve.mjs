// Serves a built application (`web/run.sh <app> build`): `node serve.mjs <dir> [<address>]`. The address is a port, which
// is served on this machine's loopback, or `<host>:<port>` (a bracketed host for IPv6) to serve on another address, such
// as a private network's. It is never served on every interface unless the address says so. Port 0 takes any free port.
// It prints the address it serves, as one line.

import { createServer } from "node:http"
import { readFile } from "node:fs/promises"
import { basename, extname, join, normalize, resolve, sep } from "node:path"

const [dir, address = "8788"] = process.argv.slice(2)
const listening = /^(?:(?<host>[^:[\]]+|\[[^\]]+\]):)?(?<port>\d+)$/.exec(address)?.groups
if (dir === undefined || listening === undefined) {
  console.error("usage: node serve.mjs <dir> [<port> | <host>:<port>]")
  process.exit(64)
}
const { host = "127.0.0.1", port } = listening
const base = resolve(dir)
const TYPES = { ".html": "text/html", ".css": "text/css; charset=utf-8", ".json": "application/json", ".js": "text/javascript", ".mjs": "text/javascript", ".wasm": "application/wasm", ".ttf": "font/ttf", ".woff2": "font/woff2", ".typ": "text/plain; charset=utf-8", ".mp4": "video/mp4", ".svg": "image/svg+xml" }

// The place of each deck a remote moves, held in memory by the deck's name: the last write wins and nothing outlives the
// server. `GET /place/<deck>` reads it, `POST /place/<deck>` writes it (a slide number, from 1, as JSON) and answers with
// it, and `GET /place/<deck>/stream` sends it as server-sent events, at once if the deck has one and at every write.
const PLACE = /^\/place\/([\w-]+)(\/stream)?$/
const decks = new Map()
const deck = name => decks.get(name) ?? decks.set(name, { number: undefined, watching: new Set() }).get(name)
const BODY_LIMIT = 32

const text = request =>
  new Promise((done, lost) => {
    const chunks = []
    let size = 0
    request.on("data", chunk => ((size += chunk.length) > BODY_LIMIT ? lost(new Error("too long")) : chunks.push(chunk)))
    request.on("end", () => done(Buffer.concat(chunks).toString()))
    request.on("error", lost)
  })

async function place(request, response, held, stream) {
  const frame = number => `data: ${number}\n\n`
  if (request.method === "GET" && stream) {
    response.writeHead(200, { "content-type": "text/event-stream", "cache-control": "no-cache" })
    if (held.number !== undefined) response.write(frame(held.number))
    held.watching.add(response)
    return void response.on("close", () => held.watching.delete(response))
  }
  if (request.method === "GET") return void (held.number === undefined ? response.writeHead(404).end("no place yet") : response.writeHead(200).end(String(held.number)))
  if (request.method !== "POST" || stream) return void response.writeHead(405).end()
  const written = await text(request).then(Number, () => NaN)
  if (!Number.isSafeInteger(written) || written < 1) return void response.writeHead(400).end("a slide number, from 1")
  held.number = written
  for (const watcher of held.watching) watcher.write(frame(written))
  response.writeHead(200).end(String(written))
}

// The path a request names, or undefined where it names no address: `//?again` has no host, `/%` is no escape.
const pathOf = url => {
  try {
    return normalize(decodeURIComponent(new URL(url, "http://localhost").pathname))
  } catch {
    return undefined
  }
}

// The part of a file of `size` bytes that a request asks for, from `start` up to `end`: all of it where it names none. A
// browser seeks only in a film that is served in parts.
const partOf = (range, size) => {
  const [, first = "", last = ""] = /^bytes=(\d*)-(\d*)$/.exec(range ?? "") ?? []
  if (first === "" && last === "") return { start: 0, end: size, whole: true }
  if (first === "") return { start: Math.max(0, size - Number(last)), end: size, whole: false }
  return { start: Number(first), end: last === "" ? size : Math.min(size, Number(last) + 1), whole: false }
}

createServer(async (request, response) => {
  const path = pathOf(request.url ?? "/")
  if (path === undefined) return void response.writeHead(400).end("not an address")
  const named = PLACE.exec(path)
  if (named !== null) return place(request, response, deck(named[1]), named[2] !== undefined)
  const file = resolve(join(base, path.endsWith("/") ? `${path}index.html` : path))
  if (!file.startsWith(base + sep)) return void response.writeHead(403).end()
  try {
    const body = await readFile(file)
    const { start, end, whole } = partOf(request.headers.range, body.length)
    const headers = { "content-type": TYPES[extname(file)] ?? "application/octet-stream", "accept-ranges": "bytes" }
    if (whole) return void response.writeHead(200, headers).end(body)
    if (start >= end) return void response.writeHead(416, { "content-range": `bytes */${body.length}` }).end()
    response.writeHead(206, { ...headers, "content-range": `bytes ${start}-${end - 1}/${body.length}` }).end(body.subarray(start, end))
  } catch (lost) {
    // A page in a directory is asked for without its last `/`. The files it names are beside it, so the browser has to ask again with one.
    if (lost.code === "EISDIR") return void response.writeHead(308, { location: `${encodeURIComponent(basename(file))}/${new URL(request.url, "http://localhost").search}` }).end()
    response.writeHead(404).end("not found")
  }
}).listen(Number(port), host.replace(/^\[(.*)\]$/, "$1"), function () {
  console.log(`http://${host}:${this.address().port}/`)
})
