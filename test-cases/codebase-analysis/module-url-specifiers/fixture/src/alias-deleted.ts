export const start = () => new Worker(new URL("@/workers/deleted.worker.ts", import.meta.url), { type: "module" });
