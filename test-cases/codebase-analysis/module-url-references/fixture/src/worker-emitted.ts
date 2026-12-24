export const startResize = (): Worker =>
  new Worker(new URL("./resize.worker.js", import.meta.url), { type: "module" });
