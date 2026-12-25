import { Worker } from "bullmq";

export const worker = new Worker("jobs", async () => {});
