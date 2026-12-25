const script = new URL("@/workers/resize.worker.ts", import.meta.url);

export const start = () => new Worker(script, { type: "module" });
