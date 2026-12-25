const script = new URL("./crop.worker.ts", import.meta.url);

export const startCrop = (): Worker => new Worker(script, { type: "module" });
