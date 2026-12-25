export const start = () => new Worker(new URL("@/workers/gone.worker.ts", import.meta.url), { type: "module" });
