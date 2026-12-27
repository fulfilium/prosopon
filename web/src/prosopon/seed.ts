// What a page draws once and nobody can guess: the seed of a key, or the name of a run of the program.

export namespace seed {
  // 32 random bytes in hex, new at each call.
  export const drawn = (): string => Array.from(crypto.getRandomValues(new Uint8Array(32)), byte => byte.toString(16).padStart(2, "0")).join("")
}
export default seed
