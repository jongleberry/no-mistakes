import * as threads from "node:worker_threads";

export const startCrop = () => new threads.Worker(new URL("./crop.worker.js", import.meta.url));
