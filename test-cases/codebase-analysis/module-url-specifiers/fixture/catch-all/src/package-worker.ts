export const start = () => new Worker(new URL("@gallery/codec/worker", import.meta.url), { type: "module" });
