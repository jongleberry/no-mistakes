export const start = () => new Worker(new URL("@gallery/filters/blur", import.meta.url), { type: "module" });
