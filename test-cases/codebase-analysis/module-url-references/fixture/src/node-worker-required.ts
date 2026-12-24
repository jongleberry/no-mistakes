const { Worker } = require("node:worker_threads");

export const startResize = () => new Worker(new URL("./resize.worker.ts", import.meta.url));
