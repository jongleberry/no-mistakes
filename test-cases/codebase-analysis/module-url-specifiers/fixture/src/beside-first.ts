export const start = () => new Worker(new URL("shared/score.worker.ts", import.meta.url), { type: "module" });
