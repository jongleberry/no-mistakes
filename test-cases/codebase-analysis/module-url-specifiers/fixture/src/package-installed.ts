export const start = () => new Worker(new URL("image-editor/esm/editor.worker.js", import.meta.url), { type: "module" });
