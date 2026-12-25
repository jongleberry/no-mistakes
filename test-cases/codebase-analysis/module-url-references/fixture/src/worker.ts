export const startResize = (): Worker =>
  new Worker(new URL("./resize.worker.ts", import.meta.url), { type: "module" });
