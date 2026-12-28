// The source field's typesetter, in a worker (`prosopon/away.ts`), with the compiler and fonts the page serves in `typst/`.

import { serve } from "../prosopon/away"
import sourcework from "../prosopon/sourcework"

const at = (file: string): URL => new URL(`./typst/${file}`, self.location.href)

serve(sourcework.load({
  script: at("typeset.js"),
  wasm: at("typeset_bg.wasm"),
  fonts: ["DejaVuSans.ttf", "DejaVuSans-Bold.ttf", "DejaVuSansMono.ttf"].map(at),
}))
