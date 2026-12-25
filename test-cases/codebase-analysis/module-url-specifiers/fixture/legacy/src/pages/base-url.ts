export const start = () => new Worker(new URL("jobs/crop.worker.ts", import.meta.url), { type: "module" });
