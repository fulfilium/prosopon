// The balancing toy's page. The module plays the toy and draws it; this script gives it each frame's time and the finger.

import canvas from "../prosopon/canvas"
import plain from "../prosopon/plain"
import init, { BalancingPage, Play } from "./balancingpole.js"

await init({ module_or_path: new URL("./balancingpole_bg.wasm", import.meta.url) })
const play = new Play(performance.now())
const says = document.getElementById("says")!

const pole: canvas.Reading = {
  reading: ({ props, wide, high, now, ink }) => {
    const words = play.draw(props, now, wide, high, ink("--edge"), ink("--sight"), ink("--thought"), ink("--ink"))
    const said = play.says()
    if (says.textContent !== said) says.textContent = said
    return words
  },
}

// One finger pushes at a time, and the finger that came down first is the one.
let finger: number | undefined
const point = (event: PointerEvent, box: Element): readonly [number, number, number, number, number] => {
  const { left, top, width, height } = box.getBoundingClientRect()
  return [event.timeStamp, event.clientX - left, event.clientY - top, width, height]
}
addEventListener("pointerdown", event => {
  const box = event.target instanceof Element ? event.target.closest(".pole") : null
  if (box === null || finger !== undefined || event.button !== 0) return
  finger = event.pointerId
  box.setPointerCapture(finger)
  play.press(...point(event, box))
})
addEventListener("pointermove", event => {
  if (event.pointerId === finger) play.slide(...point(event, document.querySelector(".pole")!))
})
// The browser takes the capture back in every way in which a push ends: lifted, cancelled, or interrupted by a menu.
addEventListener("lostpointercapture", event => {
  if (event.pointerId !== finger) return
  finger = undefined
  play.lift(event.timeStamp)
})

plain.mount({ page: "balancingpole", make: flags => new BalancingPage(flags), parts: canvas.parts({ pole }) })
