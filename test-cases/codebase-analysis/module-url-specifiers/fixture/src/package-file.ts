export const start = () => new Worker(new URL("@gallery/plain/src/plain.worker.js", import.meta.url), { type: "module" });
