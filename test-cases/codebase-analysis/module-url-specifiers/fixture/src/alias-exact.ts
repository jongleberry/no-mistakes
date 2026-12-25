export const start = () => new Worker(new URL("encoder", import.meta.url), { type: "module" });
