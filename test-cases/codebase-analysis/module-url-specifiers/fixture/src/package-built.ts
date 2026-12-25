export const start = () => new Worker(new URL("@gallery/plain/src/grain.worker.js", import.meta.url), { type: "module" });
