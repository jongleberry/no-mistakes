export const start = () => new Worker(new URL("@/workers", import.meta.url), { type: "module" });
