const script = new URL("./resize.worker.ts", import.meta.url);

export const startResize = (): Worker => new Worker(script, { type: "module" });
