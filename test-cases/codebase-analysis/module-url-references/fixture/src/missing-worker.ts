export const startCrop = (): Worker =>
  new Worker(new URL("./crop.worker.ts", import.meta.url), { type: "module" });
