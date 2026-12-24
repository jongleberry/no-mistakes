import { Worker } from "job-queue";

export const resizeJobs = new Worker("resize", new URL("./resize.worker.ts", import.meta.url));
