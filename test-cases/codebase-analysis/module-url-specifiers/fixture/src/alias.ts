export const start = () => new Worker(new URL("@/workers/resize.worker.ts", import.meta.url), { type: "module" });
