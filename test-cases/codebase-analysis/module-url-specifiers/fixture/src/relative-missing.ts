export const start = () => new Worker(new URL("./gone.worker.ts", import.meta.url), { type: "module" });
