export const startResize = (): Worker =>
  new Worker(new URL("./resize.worker", import.meta.url), { type: "module" });
