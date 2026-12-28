// The thread that holds the store of the two programs of `?page=tally`.

import device from "../prosopon/device"
import line from "../prosopon/line"
import sources from "../prosopon/sources"
import thread from "../prosopon/thread"
import init, { ExampleThread } from "./example.js"
import { KEPT, flags, through } from "./pair"

const office = new URLSearchParams(self.location.search).get("office")

const opening = async (): Promise<thread.Kept<readonly line.Said[]>> => {
  if (office === null) throw new Error("the worker is told no office")
  await init({ module_or_path: new URL("./example_bg.wasm", import.meta.url) })
  const kept = await device.open(KEPT, thread.restart)
  const [own, server] = [line.kept(kept), sources.over<readonly line.Said[]>(through(office))]
  return { program: new ExampleThread(flags(kept.held)), holds: holder => (holder === "Device" ? own : server) }
}

thread.serve(opening())
