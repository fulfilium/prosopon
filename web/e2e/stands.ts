// Until what has just moved or come on a page takes a raw press (`stay.ts`).

import stay from "../src/prosopon/stay";

export const stands = (): Promise<void> => new Promise((done) => setTimeout(done, stay.WINDOW_MS));
