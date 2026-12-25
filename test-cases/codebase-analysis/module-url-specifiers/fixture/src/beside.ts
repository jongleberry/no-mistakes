export const start = () => new Worker(new URL("beside.worker.js", import.meta.url), { type: "module" });
