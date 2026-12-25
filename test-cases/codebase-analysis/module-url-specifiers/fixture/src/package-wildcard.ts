export const start = () => new Worker(new URL("@gallery/filters/workers/sharpen", import.meta.url), { type: "module" });
