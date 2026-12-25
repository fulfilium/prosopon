/** Numbers from a seed, so a failing order is found again. */
export const numbers = (seed: number) => (below: number): number => {
  seed = (Math.imul(seed, 1103515245) + 12345) >>> 0;
  return (seed >>> 16) % below;
};
