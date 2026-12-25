export const start = () => new Worker(new URL("@/workers/resize.worker.js", import.meta.url), { type: "module" });
