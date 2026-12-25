export const start = () => new Worker(new URL("@/workers/blend.worker.js", import.meta.url), { type: "module" });
