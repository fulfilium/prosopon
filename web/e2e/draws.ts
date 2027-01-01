// How often each picture of `canvas.parts` has been drawn and how many frames the page has asked for, counted where a
// picture is played and where a frame is asked.

import type { Page } from "../harness/cdp";

const counts = `(() => {
  window.draws = new Map();
  window.framesAsked = 0;
  const ask = window.requestAnimationFrame.bind(window);
  window.requestAnimationFrame = (f) => (window.framesAsked++, ask(f));
  const reset = CanvasRenderingContext2D.prototype.resetTransform;
  CanvasRenderingContext2D.prototype.resetTransform = function () {
    window.draws.set(this.canvas, (window.draws.get(this.canvas) ?? 0) + 1);
    return reset.call(this);
  };
})()`;

/** Counts in the documents the page loads until the answer is called. */
export const countsDraws = (page: Page): Promise<() => Promise<void>> => page.beforeEveryDocument(counts);

/** An expression for the draws of the canvas `selector` names, the `n`th of them. */
export const draws = (selector: string, n = 0): string => `(window.draws.get(document.querySelectorAll(${JSON.stringify(selector)})[${n}]) ?? 0)`;

export const framesAsked = `window.framesAsked`;

/** Long enough for a picture that has something to draw to have drawn it. */
export const settles = (): Promise<void> => new Promise((done) => setTimeout(done, 300));
