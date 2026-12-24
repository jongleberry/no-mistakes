import { Worker } from "node:worker_threads";

export const startResize = (): Worker => new Worker(new URL("./resize.worker.ts", import.meta.url));
