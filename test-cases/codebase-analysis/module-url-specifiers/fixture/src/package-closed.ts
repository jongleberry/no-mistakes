export const start = () => new Worker(new URL("@gallery/codec/src/private.worker.ts", import.meta.url), { type: "module" });
