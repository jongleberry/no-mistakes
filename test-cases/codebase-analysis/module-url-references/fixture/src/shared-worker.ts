export const connect = (): SharedWorker =>
  new SharedWorker(new URL("./resize.worker.ts", import.meta.url));
