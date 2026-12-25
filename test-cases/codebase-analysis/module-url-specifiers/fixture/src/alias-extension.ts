export const start = () => new Worker(new URL("@/workers/resize.worker", import.meta.url), { type: "module" });
