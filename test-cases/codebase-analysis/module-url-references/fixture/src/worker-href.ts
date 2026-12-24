export const startCrop = () => new Worker(new URL("./crop.worker.js", import.meta.url).href);
